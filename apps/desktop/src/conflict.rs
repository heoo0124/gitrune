//! V5 W10 (gap G14): merge/rebase conflict UX — the operation banner, the title-bar
//! Merge/Rebase widget, the Conflicts dialog, whole-file Accept Yours/Theirs, the
//! continue/abort/skip control flow and the three-pane merge editor tab.
//!
//! Spec sources (read for this slice; file:line in the comments):
//! * `src/features/vcs/operations.tsx:214-247` — `OperationBanner` (role=status, aria =
//!   IN_PROGRESS[op] else "Merge conflicts"; text operationTitle/`Unresolved merge
//!   conflicts`; ` · N conflict(s)` / ` · commit to conclude`; "Resolve…" link when
//!   conflicts; short Continue/Skip/Abort links per operationControls, continue disabled
//!   while conflicts) and `controlOperation` (:153-211, the refresh→guard→runGitOperation
//!   sequence with the per-op progress/success tables + `{label} failed`).
//! * `src/features/vcs/MergeRebaseWidget.tsx:28-63` — title-bar group (aria "Merge
//!   conflicts", icon-only 16px: Resolve Conflicts… / Continue <Noun> / Abort <Noun>).
//! * `src/features/vcs/conflictsUi.tsx:34-64,66-170` — the Conflicts dialog (title
//!   "Conflicts" 600, footerStart operationTitle, header `N file(s) with conflicts` /
//!   `All conflicts resolved`, list aria "Conflicted files" rows 22px, buttons
//!   conclude|Accept Yours|Accept Theirs|Merge…|Close) + `acceptSide` (runOp
//!   `Accept yours for ${base}` → conflict versions → write/delete → stage → `${base}
//!   resolved`) + the continueWhenResolved auto-continue (:25-32,70-78).
//! * `src/features/vcs/index.ts:180-215` — the "Merge conflicts" sticky warning balloon
//!   (key vcs.conflicts, actions ["Resolve…"]) and the cleared-with-operation balloon
//!   ("All conflicts resolved" + Continue/Abort or "Commit…" for merge).
//! * `src/features/vcs/conflicts.ts` — marker parsing (:24-82, markers exactly 7 chars +
//!   `" "|CR|LF` boundary), `resolutionText` (:91-108, rebase reverses the sides),
//!   `resolveAll`, `mergeTitles` (:130-161).
//! * `src/features/vcs/mergeDiff3.ts` + `mergeModel.ts` — the merge model: line-level
//!   diff3 clusters (`diff3` :44-137, `classify` :146-164, `mergeChanges` :188-221 with
//!   the word-level `tryResolve` :235-271), the result starts as the BASE with every
//!   change undecided (`startMerge` :90-131), accept/ignore/auto semantics (:165-208),
//!   `revertResolved` (:303-314) and `summarize` (:333-344).
//! * `src/features/vcs/MergeEditor.tsx:94-619` — the tab: binary guard (:105-107), the
//!   labels (:581-587), Apply-with-unresolved confirm (:281-299), writeResolved
//!   (:262-279: `Resolve ${base}` / `${base}: conflicts resolved`, delete-when-null),
//!   the Accept/Cancel overwrite confirms (:307-335) and the error/resolved placeholder
//!   states (:559-576).
//! * `src/features/vcs/MergeToolbar.tsx:13-91` — toolbar order/titles/status text and the
//!   footer groups [Accept Yours, Accept Theirs] / [Cancel, Apply].
//! * `src/features/vcs/mergeActions.ts:5-76` — the `merge.*` action ids + titles (the
//!   Find-Action names "Apply Merge Result" / "Cancel Merge" / "Merge Settings").
//! * `src/features/vcs/conflictBanner.ts:13-28` + `actions.tsx:549-592` — the editor
//!   conflict banner (the shell's `meta.banner()` host renders it for conflicted files)
//!   and the five caret-level ids (vcs.acceptYours/acceptTheirs/acceptBoth/
//!   nextConflict/prevConflict).
//!
//! Engine surface: [`crate::engine::Engine::vcs_conflict_versions`] (mirrors
//! `vcs_conflict_versions` → `Repo::merge_versions`, lib.rs:1473-1487: ours = the USER's
//! side, swapped for a rebase; `sides` carries who-is-who; the file on disk already holds
//! diff3 markers because ide-vcs writes them via merge_file) and
//! [`crate::engine::Engine::vcs_op_run`] (continue/abort/skip of the stopped operation).
//!
//! Deviations (registered in %TEMP%\v5w10\coverage.md):
//! * D-20 the three panes are keyed read-only text rows (kit CodeEditor ×3 with the
//!   CM-merge extensions is not portable); the RESULT pane edits happen through change
//!   decisions, free typing arrives with the W14 editor work. Per-change gutters are
//!   buttons at the change's first line rather than cm-gutter widgets.
//! * The merge model's line alignment reuses [`crate::diff::align`] (patience-lite LCS)
//!   instead of @codemirror/merge's diff, and the chunk-optimizer edge trim
//!   (optimizeLineChunks) is not applied — clusters, classify, auto-resolve and the
//!   accept/ignore/auto model itself are ported verbatim; pathological inputs may cluster
//!   differently (the model semantics stay IntelliJ's).
//! * G14 rows for the interactive-rebase dialog, GitMergeDiff and the merge/rebase
//!   dialogs belong to W11/W12 slices (coverage registers the deferrals).

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use rune::{El, Key, KeyEvent, ScrollSpec, col, icon, row, text};
use rune_kit::{ButtonVariant, Kit, Menu, MenuItem, MenuState};

use ide_vcs::MergeSides;

use crate::app::{App, UiOps};
use crate::engine::Engine;
use crate::notify;
use crate::{changes as ch, icons, theme};

// ---------------------------------------------------------------------------
// Pure model: markers (conflicts.ts)

/// A well-formed conflict block (conflicts.ts `ConflictBlock`, the fields the shell uses).
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Char offset of the `<<<<<<<` line start.
    pub from: usize,
    /// Char offset just past the `>>>>>>>` line INCLUDING its terminator.
    pub to: usize,
    pub ours: String,
    pub base: Option<String>,
    pub theirs: String,
    pub ours_label: String,
    pub theirs_label: String,
}

fn is_marker(line: &str, marker: &str) -> bool {
    if !line.starts_with(marker) {
        return false;
    }
    // length === 7 (to end of line) or char 7 is ' ' | '\r' | '\n' (conflicts.ts:29-30).
    let rest = &line[marker.len()..];
    rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\r') || rest.starts_with('\n')
}

fn split_lines(text: &str) -> Vec<(usize, String)> {
    // (offset, line WITH terminator) — `[^\n]*\n|[^\n]+` (mergeDiff3.ts:167).
    let mut out = Vec::new();
    let mut pos = 0usize;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let start = i;
        while i < chars.len() && chars[i] != '\n' {
            i += 1;
        }
        if i < chars.len() {
            i += 1; // keep the terminator
        }
        out.push((pos, chars[start..i].iter().collect()));
        // pos advances in BYTES (the reference is UTF-16 offsets; the shell keys
        // everything off char offsets and slices via a char vector — consistent).
        pos = i;
    }
    out
}

/// `parseConflicts` (conflicts.ts:33-82): finds well-formed blocks; `<<<<<<<` resets the
/// scan (a nested start ends the candidate), `|||||||` only counts before the separator,
/// and a block needs BOTH `=======` and `>>>>>>>`. Unfinished/nested starts are skipped
/// exactly like the reference (`continue`). Offsets are char offsets of `text`.
pub fn parse_conflicts(text: &str) -> Vec<Block> {
    let chars: Vec<char> = text.chars().collect();
    let lines = split_lines(text);
    let line_start = |i: usize| -> usize { if i >= lines.len() { chars.len() } else { lines[i].0 } };
    let line_end =
        |i: usize| -> usize { if i >= lines.len() { chars.len() } else { lines[i].0 + lines[i].1.chars().count() } };
    let slice = |a: usize, b: usize| -> String {
        if a >= b {
            return String::new();
        }
        chars[a..b].iter().collect()
    };
    let line_text = |i: usize| -> String { if i >= lines.len() { String::new() } else { lines[i].1.clone() } };
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        if !is_marker(&line_text(i), "<<<<<<<") {
            i += 1;
            continue;
        }
        let mut base_at: isize = -1;
        let mut sep_at: isize = -1;
        let mut end_at: isize = -1;
        let mut j = i + 1;
        while j < lines.len() {
            let t = line_text(j);
            if is_marker(&t, "<<<<<<<") {
                break;
            }
            if sep_at < 0 && base_at < 0 && is_marker(&t, "|||||||") {
                base_at = j as isize;
            } else if sep_at < 0 && is_marker(&t, "=======") {
                sep_at = j as isize;
            } else if sep_at >= 0 && is_marker(&t, ">>>>>>>") {
                end_at = j as isize;
                break;
            }
            j += 1;
        }
        if sep_at < 0 || end_at < 0 {
            i += 1;
            continue;
        }
        let (sep, end) = (sep_at as usize, end_at as usize);
        let ours_end = if base_at >= 0 { base_at as usize } else { sep };
        let label = |l: &str, m: &str| -> String {
            let s = l.strip_prefix(m).unwrap_or("");
            s.trim().to_string()
        };
        out.push(Block {
            from: line_start(i),
            to: line_end(end),
            ours: slice(line_start(i + 1), line_start(ours_end)),
            base: if base_at >= 0 { Some(slice(line_start(base_at as usize + 1), line_start(sep))) } else { None },
            theirs: slice(line_end(sep), line_start(end)),
            ours_label: label(&line_text(i), "<<<<<<<"),
            theirs_label: label(&line_text(end), ">>>>>>>"),
        });
        i = end + 1;
    }
    out
}

/// A choice in user terms (conflicts.ts `Resolution`): "ours" = the user's work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Ours,
    Theirs,
    Both,
    Base,
}

/// `resolutionText` (conflicts.ts:91-108). `reversed` (a rebase) swaps the sides, as
/// IDEA does — git writes the upstream into the `<<<<<<<` section there.
pub fn resolution_text(block: &Block, how: Resolution, reversed: bool) -> String {
    let yours = if reversed { &block.theirs } else { &block.ours };
    let theirs = if reversed { &block.ours } else { &block.theirs };
    match how {
        Resolution::Ours => yours.clone(),
        Resolution::Theirs => theirs.clone(),
        Resolution::Base => block.base.clone().unwrap_or_default(),
        Resolution::Both => {
            if !yours.is_empty() && !yours.ends_with('\n') {
                format!("{yours}\n{theirs}")
            } else {
                format!("{yours}{theirs}")
            }
        }
    }
}

/// `resolveAll` (conflicts.ts:111-120): every block the same way.
pub fn resolve_all(text: &str, how: Resolution, reversed: bool) -> String {
    let blocks = parse_conflicts(text);
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut pos = 0usize;
    for b in &blocks {
        out.extend(chars[pos..b.from].iter());
        out.push_str(&resolution_text(b, how, reversed));
        pos = b.to;
    }
    out.extend(chars[pos..].iter());
    out
}

/// `blockAt` (conflicts.ts:122-124): the block containing an offset (an empty-range block
/// matches at its own offset).
pub fn block_at(blocks: &[Block], offset: usize) -> Option<usize> {
    blocks.iter().position(|b| b.from <= offset && offset < std::cmp::max(b.to, b.from + 1))
}

/// `mergeTitles` (conflicts.ts:130-161): the pane headers per operation.
pub fn merge_titles(sides: Option<&MergeSides>) -> (String, String) {
    let branch = sides.and_then(|s| s.branch.as_deref());
    let commit = sides.and_then(|s| s.commit.as_deref());
    let other = sides.and_then(|s| s.other_branch.as_deref());
    match sides.and_then(|s| s.operation.as_deref()) {
        Some("rebase") => (
            match (commit, branch) {
                (Some(c), Some(b)) => format!("Rebasing {c} from {b}"),
                _ => "Your changes".to_string(),
            },
            match other {
                Some(o) => format!("Already rebased commits and commits from {o}"),
                None => "Already rebased commits".to_string(),
            },
        ),
        Some("merge") => (
            match branch {
                Some(b) => format!("Changes from {b}"),
                None => "Your version".to_string(),
            },
            match (other, commit) {
                (Some(o), _) => format!("Changes from {o}"),
                (None, Some(c)) => format!("Changes from {c}"),
                (None, None) => "Changes from diverging branches".to_string(),
            },
        ),
        Some("unstash") => (
            "Your uncommitted changes".to_string(),
            match branch {
                Some(b) => format!("Changes from {b}"),
                None => "Changes from remote".to_string(),
            },
        ),
        Some("cherry-pick") => (
            "Local Changes".to_string(),
            match commit {
                Some(c) => format!("Changes from cherry-pick {c}"),
                None => "Changes from cherry-pick".to_string(),
            },
        ),
        _ => (
            match branch {
                Some(b) => format!("Your version, branch {b}"),
                None => "Your version".to_string(),
            },
            match commit {
                Some(c) => format!("Changes from {c}"),
                None => "Theirs (incoming)".to_string(),
            },
        ),
    }
}

// ---------------------------------------------------------------------------
// Pure model: the operation banner + widget (operations.tsx, MergeRebaseWidget.tsx)

/// `inProgress` (operations.tsx:51-53): the raw branch_info operation narrowed to the
/// five kinds the UI knows.
pub fn in_progress(op: Option<&str>) -> Option<&'static str> {
    match op {
        Some("rebase") => Some("rebase"),
        Some("merge") => Some("merge"),
        Some("cherry-pick") => Some("cherry-pick"),
        Some("revert") => Some("revert"),
        Some("am") => Some("am"),
        _ => None,
    }
}

/// `operationControls` (operations.tsx:74-79): merge is concluded by committing, so it
/// only offers Abort.
pub fn operation_controls(op: &str) -> &'static [&'static str] {
    match op {
        "merge" => &["abort"],
        "rebase" | "am" => &["continue", "skip", "abort"],
        _ => &["continue", "abort"],
    }
}

/// One banner link.
#[derive(Clone, Debug, PartialEq)]
pub struct BannerLink {
    pub label: String,
    /// Action id dispatched by the click.
    pub id: &'static str,
    pub disabled: bool,
}

/// Everything `OperationBanner` renders (operations.tsx:214-247), None = not rendered.
#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub aria: String,
    pub icon_warning: bool,
    pub title: String,
    pub suffix: String,
    pub links: Vec<BannerLink>,
}

pub fn banner(op: Option<&str>, head: Option<&str>, conflicts: usize, busy: bool) -> Option<Banner> {
    let op = in_progress(op);
    if op.is_none() && conflicts == 0 {
        return None;
    }
    let title = match op {
        Some(o) => notify::operation_title(o, head),
        None => "Unresolved merge conflicts".to_string(),
    };
    let suffix = if conflicts > 0 {
        notify::banner_conflict_suffix(conflicts)
    } else if op == Some("merge") {
        notify::COMMIT_TO_CONCLUDE_SUFFIX.to_string()
    } else {
        String::new()
    };
    let mut links = Vec::new();
    if conflicts > 0 {
        links.push(BannerLink { label: "Resolve\u{2026}".to_string(), id: "vcs.resolveConflicts", disabled: false });
    }
    if let Some(o) = op {
        for c in operation_controls(o) {
            // SHORT labels in the banner (:234-244), NOT the operation-named ones.
            let label = match *c {
                "continue" => "Continue",
                "skip" => "Skip",
                _ => "Abort",
            };
            let id = banner_control_id(o, c);
            links.push(BannerLink {
                label: label.to_string(),
                id,
                disabled: busy || (*c == "continue" && conflicts > 0),
            });
        }
    }
    Some(Banner { aria: o_aria(op, conflicts).to_string(), icon_warning: conflicts > 0, title, suffix, links })
}

fn o_aria(op: Option<&str>, _conflicts: usize) -> &'static str {
    match op {
        Some(o) => notify::in_progress_label(o),
        None => "Merge conflicts",
    }
}

pub fn banner_control_id(op: &str, control: &str) -> &'static str {
    match (op, control) {
        ("merge", "abort") => "vcs.merge.abort",
        ("rebase", "abort") => "vcs.rebase.abort",
        ("rebase", "continue") => "vcs.rebase.continue",
        ("rebase", "skip") => "vcs.rebase.skip",
        ("cherry-pick", "abort") => "vcs.cherryPick.abort",
        ("cherry-pick", "continue") => "vcs.cherryPick.continue",
        ("revert", "abort") => "vcs.revert.abort",
        ("revert", "continue") => "vcs.revert.continue",
        ("am", "abort") => "vcs.am.abort",
        ("am", "continue") => "vcs.am.continue",
        _ => "vcs.merge.abort",
    }
}

// ---------------------------------------------------------------------------
// Merge model (mergeDiff3.ts + mergeModel.ts)

/// `ChangeKind` (mergeDiff3.ts:140).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Left,
    Right,
    Both,
    Conflict,
}

pub type Side = u8; // 0 left (yours), 1 right (theirs)
pub const LEFT: Side = 0;
pub const RIGHT: Side = 1;

pub fn opposite(side: Side) -> Side {
    1 - side
}

/// One merge change (`MergeChange`): positions are char offsets INTO the result.
#[derive(Clone, Debug)]
pub struct Change {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
    pub left: String,
    pub base: String,
    pub right: String,
    /// Char ranges in the side texts (MergeToolbar gutters/labels; kept for parity).
    pub left_range: (usize, usize),
    pub right_range: (usize, usize),
    /// The word-level merge of a conflict whose sides touched different words.
    pub auto: Option<String>,
    pub done_left: bool,
    pub done_right: bool,
    /// One conflict side was taken; the other still waits (appended on accept).
    pub oneside: bool,
}

impl Change {
    pub fn is_resolved(&self) -> bool {
        self.done_left && self.done_right
    }
    pub fn is_conflict(&self) -> bool {
        self.kind == Kind::Conflict
    }
    /// `changesSide` (mergeModel.ts:42-43).
    pub fn changes_side(&self, side: Side) -> bool {
        self.kind == Kind::Both
            || self.kind == Kind::Conflict
            || (side == LEFT && self.kind == Kind::Left)
            || (side == RIGHT && self.kind == Kind::Right)
    }
    pub fn text_of(&self, side: Side) -> &str {
        if side == LEFT { &self.left } else { &self.right }
    }
    pub fn done(&self, side: Side) -> bool {
        if side == LEFT { self.done_left } else { self.done_right }
    }
}

/// `classify` (mergeDiff3.ts:146-164): which sides changed a stretch.
pub fn classify(left: &str, base: &str, right: &str) -> Option<Kind> {
    if base.is_empty() {
        if left.is_empty() {
            return Some(Kind::Right);
        }
        if right.is_empty() {
            return Some(Kind::Left);
        }
        return Some(if left == right { Kind::Both } else { Kind::Conflict });
    }
    if left.is_empty() && right.is_empty() {
        return Some(Kind::Both);
    }
    let unchanged_left = base == left;
    let unchanged_right = base == right;
    if unchanged_left && unchanged_right {
        return None;
    }
    if unchanged_left {
        return Some(Kind::Right);
    }
    if unchanged_right {
        return Some(Kind::Left);
    }
    Some(if left == right { Kind::Both } else { Kind::Conflict })
}

/// One change span between the base and a side: (base_from, base_to, side_from, side_to)
/// in LINE indices. Derived from [`crate::diff::align`] (Eq/Del/Ins over line keys,
/// patience-lite) — the deviation NOTE in the header covers the algorithm edge.
fn line_spans(base: &[String], side: &[String]) -> Vec<(usize, usize, usize, usize)> {
    let ops = crate::diff::align(base, side, crate::diff::IgnorePolicy::None);
    let mut out = Vec::new();
    let (mut ia, mut ib, mut i) = (0usize, 0usize, 0usize);
    while i < ops.len() {
        if ops[i] == crate::diff::Op::Eq {
            ia += 1;
            ib += 1;
            i += 1;
            continue;
        }
        let from_a = ia;
        let from_b = ib;
        while i < ops.len() && ops[i] != crate::diff::Op::Eq {
            match ops[i] {
                crate::diff::Op::Del => ia += 1,
                crate::diff::Op::Ins => ib += 1,
                crate::diff::Op::Eq => unreachable!(),
            }
            i += 1;
        }
        out.push((from_a, ia, from_b, ib));
    }
    out
}

/// The diff3 CLUSTER merge (mergeDiff3.ts:99-135) over line-index spans: overlapping or
/// touching changes of the two sides form one cluster.
fn clusters(
    lc: &[(usize, usize, usize, usize)],
    rc: &[(usize, usize, usize, usize)],
) -> Vec<((usize, usize), (usize, usize), (usize, usize))> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    let (mut shift_l, mut shift_r) = (0isize, 0isize);
    while i < lc.len() || j < rc.len() {
        let from_left = i < lc.len() && (j >= rc.len() || lc[i].0 <= rc[j].0);
        let first = if from_left { lc[i] } else { rc[j] };
        let start = first.0 as isize;
        let mut end = first.1 as isize;
        let mut grow_l: isize = 0;
        let mut grow_r: isize = 0;
        if from_left {
            grow_l += (first.3 - first.2) as isize - (first.1 - first.0) as isize;
            i += 1;
        } else {
            grow_r += (first.3 - first.2) as isize - (first.1 - first.0) as isize;
            j += 1;
        }
        loop {
            let mut progressed = false;
            while i < lc.len() && lc[i].0 as isize <= end {
                let c = lc[i];
                i += 1;
                end = std::cmp::max(end, c.1 as isize);
                grow_l += (c.3 - c.2) as isize - (c.1 - c.0) as isize;
                progressed = true;
            }
            while j < rc.len() && rc[j].0 as isize <= end {
                let c = rc[j];
                j += 1;
                end = std::cmp::max(end, c.1 as isize);
                grow_r += (c.3 - c.2) as isize - (c.1 - c.0) as isize;
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        out.push((
            (start as usize, end as usize),
            ((start + shift_l) as usize, std::cmp::max(0, end + shift_l + grow_l) as usize),
            ((start + shift_r) as usize, std::cmp::max(0, end + shift_r + grow_r) as usize),
        ));
        shift_l += grow_l;
        shift_r += grow_r;
    }
    out
}

fn offsets(lines: &[String]) -> Vec<usize> {
    let mut out = vec![0usize];
    for l in lines {
        out.push(out[out.len() - 1] + l.chars().count());
    }
    out
}

/// `mergeChanges` (mergeDiff3.ts:188-221): line-level three-way clusters; `None` when
/// the files are too different to compare (the reference's token cap).
pub fn merge_changes(left: &str, base: &str, right: &str) -> Option<Vec<Change>> {
    let max_tokens = 0x10000 - 0x100 - 0x800; // diff3.ts:30-32
    let l = split_lines_vec(left);
    let b = split_lines_vec(base);
    let r = split_lines_vec(right);
    let distinct = |lines: &[String]| {
        let mut s = std::collections::HashSet::new();
        for x in lines {
            s.insert(x.as_str());
            if s.len() > max_tokens {
                return false;
            }
        }
        true
    };
    if !distinct(&l) || !distinct(&b) || !distinct(&r) {
        return None;
    }
    let lc = line_spans(&b, &l);
    let rc = line_spans(&b, &r);
    let cls = clusters(&lc, &rc);
    let ol = offsets(&l);
    let ob = offsets(&b);
    let or = offsets(&r);
    let mut out = Vec::new();
    for ((bf, bt), (lf, lt), (rf, rt)) in cls {
        let (lf, lt) = (lf.min(ol.len() - 1), lt.min(ol.len() - 1));
        let (rf, rt) = (rf.min(or.len() - 1), rt.min(or.len() - 1));
        let take = |whole: &str, offs: &[usize], a: usize, bnd: usize| -> String {
            let cs: Vec<char> = whole.chars().skip(offs[a]).take(offs[bnd] - offs[a]).collect();
            cs.into_iter().collect()
        };
        let ltxt = take(left, &ol, lf, lt);
        let btxt = take(base, &ob, bf, bt);
        let rtxt = take(right, &or, rf, rt);
        let kind = match classify(&ltxt, &btxt, &rtxt) {
            Some(k) => k,
            None => continue,
        };
        let auto = if kind == Kind::Conflict && !btxt.is_empty() && !ltxt.is_empty() && !rtxt.is_empty() {
            try_resolve(&ltxt, &btxt, &rtxt)
        } else {
            None
        };
        out.push(Change {
            from: ob[bf],
            to: ob[bt],
            kind,
            left: ltxt,
            base: btxt,
            right: rtxt,
            left_range: (ol[lf], ol[lt]),
            right_range: (or[rf], or[rt]),
            auto,
            done_left: false,
            done_right: false,
            oneside: false,
        });
    }
    Some(out)
}

fn split_lines_vec(text: &str) -> Vec<String> {
    split_lines(text).into_iter().map(|(_, l)| l).collect()
}

/// `startMerge` (mergeModel.ts:90-131): CRLF-normalized sides, the result starts as the
/// BASE; when line-level comparison is impossible the whole file is one change.
pub fn start_merge(left: &str, base: &str, right: &str) -> (String, Vec<Change>) {
    let nl = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    let (left, base, right) = (nl(left), nl(base), nl(right));
    let whole = || -> Vec<Change> {
        if left == base && right == base {
            return Vec::new();
        }
        let kind = if left == right {
            Kind::Both
        } else if left == base {
            Kind::Right
        } else if right == base {
            Kind::Left
        } else {
            Kind::Conflict
        };
        vec![Change {
            from: 0,
            to: base.chars().count(),
            kind,
            left: left.clone(),
            base: base.clone(),
            right: right.clone(),
            left_range: (0, left.chars().count()),
            right_range: (0, right.chars().count()),
            auto: None,
            done_left: false,
            done_right: false,
            oneside: false,
        }]
    };
    let changes = match merge_changes(&left, &base, &right) {
        Some(v) => v,
        None => whole(),
    };
    (base, changes)
}

/// Word split (mergeDiff3.ts:223-227): `[\p{L}\p{N}\p{M}_]+|\r?\n|[^\S\r\n]+|[\s\S]`.
fn split_words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    let wordish = |c: char| c.is_alphabetic() || c.is_numeric() || c == '_';
    while i < chars.len() {
        let c = chars[i];
        if wordish(c) {
            let s = i;
            while i < chars.len() && wordish(chars[i]) {
                i += 1;
            }
            out.push(chars[s..i].iter().collect());
        } else if c == '\r' || c == '\n' {
            let mut s = String::new();
            s.push(c);
            i += 1;
            if c == '\r' && chars.get(i) == Some(&'\n') {
                s.push('\n');
                i += 1;
            }
            out.push(s);
        } else if c.is_whitespace() {
            let s = i;
            while i < chars.len() && chars[i].is_whitespace() && chars[i] != '\r' && chars[i] != '\n' {
                i += 1;
            }
            out.push(chars[s..i].iter().collect());
        } else {
            out.push(c.to_string());
            i += 1;
        }
    }
    out
}

/// Token-level diff3 clusters + merge (mergeDiff3.ts `mergeWords` via tryResolve).
fn try_resolve(left: &str, base: &str, right: &str) -> Option<String> {
    merge_words(left, base, right, false).or_else(|| merge_words(left, base, right, true))
}

fn merge_words(left: &str, base: &str, right: &str, ignore_blanks: bool) -> Option<String> {
    let squash = |t: &str| -> String {
        if !ignore_blanks {
            return t.to_string();
        }
        // HORIZONTAL_SPACE runs → a single " ".
        let mut out = String::new();
        let mut in_h = false;
        for c in t.chars() {
            if c != ' ' && c != '\t' && (c.is_whitespace() || c == '\r' || c == '\n') {
                out.push(c);
                in_h = false;
            } else if c == ' ' || c == '\t' {
                if !in_h {
                    out.push(' ');
                    in_h = true;
                }
            } else {
                out.push(c);
                in_h = false;
            }
        }
        out
    };
    let same = |a: &str, b: &str| a == b || (ignore_blanks && squash(a) == squash(b));
    let lt = split_words(left);
    let bt = split_words(base);
    let rt = split_words(right);
    // Align on the (squashed) keys; clusters over the base-token spans.
    let key = |v: &[String]| -> Vec<String> { v.iter().map(|t| squash(t)).collect() };
    let bk = key(&bt);
    let lk = key(&lt);
    let rk = key(&rt);
    let lc = token_spans(&bk, &lk);
    let rc = token_spans(&bk, &rk);
    let cls = clusters(&lc, &rc);
    let text =
        |toks: &[String], a: usize, bnd: usize| -> String { toks[a.min(toks.len())..bnd.min(toks.len())].concat() };
    let mut out = String::new();
    let (mut l, mut b, mut r) = (0usize, 0usize, 0usize);
    let gap = |l_from: usize, b_from: usize, r_from: usize, l_to: usize, b_to: usize, r_to: usize, out: &mut String| {
        let gl = text(&lt, l_from, l_to);
        let gb = text(&bt, b_from, b_to);
        let gr = text(&rt, r_from, r_to);
        // Equal under the policy; a side that changed only blanks keeps its version.
        *out += if gl != gb {
            &gl
        } else if gr != gb {
            &gr
        } else {
            &gb
        };
    };
    for ((bf, bto), (lf, lto), (rf, rto)) in cls {
        gap(l, b, r, lf, bf, rf, &mut out);
        let ltxt = text(&lt, lf, lto);
        let btxt = text(&bt, bf, bto);
        let rtxt = text(&rt, rf, rto);
        let kind = classify_word(&ltxt, &btxt, &rtxt, &same);
        match kind {
            Some(Kind::Conflict) => return None,
            Some(Kind::Right) => out += &rtxt,
            _ => out += &ltxt,
        }
        l = lto;
        b = bto;
        r = rto;
    }
    gap(l, b, r, lt.len(), bt.len(), rt.len(), &mut out);
    Some(out)
}

fn classify_word(left: &str, base: &str, right: &str, same: &dyn Fn(&str, &str) -> bool) -> Option<Kind> {
    // The ignoreBlanks variant of `classify` (mergeDiff3.ts:146-164 with `same`).
    if base.is_empty() {
        if left.is_empty() {
            return Some(Kind::Right);
        }
        if right.is_empty() {
            return Some(Kind::Left);
        }
        return Some(if same(left, right) { Kind::Both } else { Kind::Conflict });
    }
    if left.is_empty() && right.is_empty() {
        return Some(Kind::Both);
    }
    let ul = same(base, left);
    let ur = same(base, right);
    if ul && ur {
        return None;
    }
    if ul {
        return Some(Kind::Right);
    }
    if ur {
        return Some(Kind::Left);
    }
    Some(if same(left, right) { Kind::Both } else { Kind::Conflict })
}

fn token_spans(base: &[String], side: &[String]) -> Vec<(usize, usize, usize, usize)> {
    // Token-level align: same Op walk as line_spans, over &str keys.
    let cb: Vec<String> = base.to_vec();
    let cs: Vec<String> = side.to_vec();
    line_spans(&cb, &cs)
}

/// The merge toolbar's needs (`MergeSummary`, mergeModel.ts:320-344).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub pending: usize,
    pub conflicts: usize,
    pub left: bool,
    pub all: bool,
    pub right: bool,
    pub simple: bool,
    pub revert: bool,
}

/// `canResolveAutomatically` (mergeModel.ts:197-201); `side=None` stands for "base".
pub fn can_resolve_automatically(result: &str, c: &Change, side: Option<Side>) -> bool {
    let chars: Vec<char> = result.chars().collect();
    let edited = {
        let cur: String = chars[c.from.min(chars.len())..c.to.min(chars.len())].iter().collect();
        cur != c.base
    };
    if edited {
        return false;
    }
    if c.is_conflict() {
        return side.is_none() && c.auto.is_some() && !c.done_left && !c.done_right;
    }
    !c.is_resolved() && (side.is_none() || c.changes_side(side.unwrap()))
}

/// One queued edit: (change index, new change, optional (from,to,insert)).
type Plan = (usize, Change, Option<(usize, usize, String)>);

fn settled(c: &Change) -> Change {
    let mut n = c.clone();
    n.done_left = true;
    n.done_right = true;
    n
}

fn mark_done(c: &Change, side: Side) -> Change {
    let mut n = c.clone();
    if side == LEFT {
        n.done_left = true;
    } else {
        n.done_right = true;
    }
    n
}

/// `accept` (mergeModel.ts:165-186) with `doc` = the current result text.
pub fn plan_accept(result: &str, c: &Change, index: usize, side: Side, resolve: bool) -> Option<Plan> {
    if c.done(side) {
        return None;
    }
    if !c.changes_side(side) {
        return Some((index, settled(c), None));
    }
    let text = c.text_of(side).to_string();
    if !c.is_conflict() {
        return Some((index, settled(c), Some((c.from, c.to, text))));
    }
    if !c.oneside {
        let partial = !resolve && !c.text_of(opposite(side)).is_empty();
        let mut next = if partial {
            let mut n = mark_done(c, side);
            n.oneside = true;
            n
        } else {
            settled(c)
        };
        next.from = c.from;
        next.to = c.from + text.chars().count();
        return Some((index, next, Some((c.from, c.to, text))));
    }
    // The other side's text is already there; this one follows it on a line of its own.
    let chars: Vec<char> = result.chars().collect();
    let there: String = chars[c.from.min(chars.len())..c.to.min(chars.len())].iter().collect();
    let insert = if !there.is_empty() && !there.ends_with('\n') { format!("\n{text}") } else { text.clone() };
    let mut next = if resolve { settled(c) } else { mark_done(c, side) };
    next.from = c.to;
    next.to = c.to + insert.chars().count();
    Some((index, next, Some((c.to, c.to, insert))))
}

/// `ignore` (mergeModel.ts:189-191).
pub fn plan_ignore(c: &Change, index: usize, side: Option<Side>) -> Plan {
    let next = match (c.is_conflict(), side) {
        (true, Some(s)) => mark_done(c, s),
        _ => settled(c),
    };
    (index, next, None)
}

/// `resolveAutomatically` (mergeModel.ts:203-208).
pub fn plan_auto(c: &Change, index: usize, side: Option<Side>, result: &str) -> Option<Plan> {
    if !can_resolve_automatically(result, c, side) {
        return None;
    }
    if c.is_conflict() {
        let text = c.auto.clone()?;
        let mut next = settled(c);
        next.from = c.from;
        next.to = c.from + text.chars().count();
        return Some((index, next, Some((c.from, c.to, text))));
    }
    let from: Side = match side {
        None => {
            if c.changes_side(LEFT) {
                LEFT
            } else {
                RIGHT
            }
        }
        Some(s) => s,
    };
    let text = c.text_of(from).to_string();
    let mut next = settled(c);
    next.from = c.from;
    next.to = c.from + text.chars().count();
    Some((index, next, Some((c.from, c.to, text))))
}

/// Applies the plans to (result, changes): edits run back-to-front so positions stay
/// valid; untouched changes shift by the edits that precede them.
pub fn apply_plans(result: &mut String, changes: &mut Vec<Change>, plans: &[Plan]) -> bool {
    if plans.is_empty() {
        return false;
    }
    let mut chars: Vec<char> = result.chars().collect();
    let mut sorted: Vec<&Plan> = plans.iter().collect();
    sorted.sort_by(|a, b| match (&a.2, &b.2) {
        (Some(x), Some(y)) => y.0.cmp(&x.0),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => b.1.from.cmp(&a.1.from),
    });
    for (_, _, edit) in &sorted {
        let Some((from, to, insert)) = edit else { continue };
        let new: Vec<char> = insert.chars().collect();
        chars.splice((*from).min(chars.len())..(*to).min(chars.len()), new);
    }
    // Re-map the untouched changes across every applied edit (CM position mapping,
    // mergeModel.ts:66-67: edges bias left for `from` and right for `to`).
    let mut edits: Vec<(usize, usize, usize)> =
        plans.iter().filter_map(|(_, _, e)| e.as_ref().map(|(f, t, i)| (*f, *t, i.chars().count()))).collect();
    edits.sort();
    let map = |pos: usize, left_bias: bool| -> usize {
        let mut acc = 0isize;
        for (f, t, ins) in &edits {
            if *t <= pos {
                acc += *ins as isize - (*t - *f) as isize;
            } else if *f < pos || (*f == pos && !left_bias) {
                // an edit that starts strictly inside (or AT a right-biased position)
                // clamps onto its start.
                return (pos.min(*f)) as isize as usize;
            }
        }
        (pos as isize + acc).max(0) as usize
    };
    for (ci, ch) in changes.iter_mut().enumerate() {
        if plans.iter().any(|p| p.0 == ci) {
            continue;
        }
        ch.from = map(ch.from, true);
        ch.to = map(ch.to, false);
    }
    // Replace the decided changes.
    for (idx, next, _) in plans {
        changes[*idx] = next.clone();
    }
    *result = chars.into_iter().collect();
    true
}

/// `summarize` (mergeModel.ts:333-344).
pub fn summarize(result: &str, changes: &[Change]) -> Summary {
    let open = changes.iter().filter(|c| !c.is_resolved());
    let pending = changes.iter().filter(|c| !c.is_resolved()).count();
    let conflicts = changes.iter().filter(|c| !c.is_resolved() && c.is_conflict()).count();
    let _ = open;
    Summary {
        pending,
        conflicts,
        left: changes.iter().any(|c| !c.is_conflict() && can_resolve_automatically(result, c, Some(LEFT))),
        all: changes.iter().any(|c| !c.is_conflict() && can_resolve_automatically(result, c, None)),
        right: changes.iter().any(|c| !c.is_conflict() && can_resolve_automatically(result, c, Some(RIGHT))),
        simple: changes.iter().any(|c| can_resolve_automatically(result, c, None)),
        revert: changes.iter().any(|c| c.is_resolved()),
    }
}

/// `applyNonConflicting(state, side)` (mergeModel.ts:287-291).
pub fn apply_non_conflicting(result: &mut String, changes: &mut Vec<Change>, side: Option<Side>) -> bool {
    let plans: Vec<Plan> = changes
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_conflict())
        .filter_map(|(i, c)| plan_auto(c, i, side, result))
        .collect();
    apply_plans(result, changes, &plans)
}

/// `resolveSimple` (mergeModel.ts:297): the auto/base action over EVERY change.
pub fn resolve_simple(result: &mut String, changes: &mut Vec<Change>) -> bool {
    let plans: Vec<Plan> = changes.iter().enumerate().filter_map(|(i, c)| plan_auto(c, i, None, result)).collect();
    apply_plans(result, changes, &plans)
}

/// `revertResolved` (mergeModel.ts:303-314): settled changes go back to the base.
pub fn revert_resolved(result: &mut String, changes: &mut Vec<Change>) -> bool {
    let mut plans = Vec::new();
    for (i, c) in changes.iter().enumerate() {
        if !c.is_resolved() {
            continue;
        }
        let mut next = c.clone();
        next.oneside = false;
        next.done_left = false;
        next.done_right = false;
        next.from = c.from;
        next.to = c.from + c.base.chars().count();
        plans.push((i, next, Some((c.from, c.to, c.base.clone()))));
    }
    apply_plans(result, changes, &plans)
}

/// Accept / ignore over all undecided changes (the footer's Accept Yours/Theirs — the
/// reference routes them through merge.accept with resolve semantics on the whole set).
pub fn accept_all(result: &mut String, changes: &mut Vec<Change>, side: Side) -> bool {
    let plans: Vec<Plan> = changes
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.done(side))
        .filter_map(|(i, c)| plan_accept(result, c, i, side, true))
        .collect();
    apply_plans(result, changes, &plans)
}

// ---------------------------------------------------------------------------
// Panel + editor state

/// A background job's outcome for a whole-file accept / the merge write:
/// (runOp title, success balloon text, engine result).
pub type AcceptInbox = Arc<Mutex<Option<(String, String, Result<(), String>)>>>;
/// The merge editor's version load (vcs_conflict_versions off the UI thread).
pub type LoadInbox = Arc<Mutex<Option<(String, Result<LoadedVersions, String>)>>>;

pub struct LoadedVersions {
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    pub sides: MergeSides,
}

/// One live merge editor tab (MergeEditor.tsx state: ours/theirs/base/sides + the model).
pub struct Editor {
    pub path: String,
    pub loading: bool,
    pub loaded: bool,
    pub error: Option<String>,
    pub sides: Option<MergeSides>,
    pub base: Option<String>,
    pub ours: String,
    pub theirs: String,
    /// vcs_conflict_versions returned None per side (deleted on that side): the
    /// footer's Accept then DELETES the file (MergeEditor.tsx:320 state.deleted).
    pub deleted_left: bool,
    pub deleted_right: bool,
    pub changes: Vec<Change>,
    pub result: String,
    /// Decisions applied since load (mergeModel's `undoDepth > 0` gate).
    pub decisions: usize,
    pub resolved: bool,
    /// The current change for Previous/Next (0-based index into `changes`).
    pub active: usize,
    pub compare_menu: MenuState,
    pub settings_menu: MenuState,
}

impl Editor {
    fn new(path: &str) -> Self {
        Editor {
            path: path.to_string(),
            loading: true,
            loaded: false,
            error: None,
            sides: None,
            base: None,
            ours: String::new(),
            theirs: String::new(),
            deleted_left: false,
            deleted_right: false,
            changes: Vec::new(),
            result: String::new(),
            decisions: 0,
            resolved: false,
            active: 0,
            compare_menu: MenuState::new(),
            settings_menu: MenuState::new(),
        }
    }

    pub fn summary(&self) -> Summary {
        summarize(&self.result, &self.changes)
    }

    /// `modified()` (MergeEditor.tsx:301): the undo history gate for the confirms.
    pub fn modified(&self) -> bool {
        self.decisions > 0
    }

    pub fn unresolved_count(&self) -> usize {
        self.changes.iter().filter(|c| !c.is_resolved()).count()
    }
}

/// A queued confirm on top of the merge editor.
pub struct Confirm {
    pub kind: ConfirmKind,
    /// The editor path this confirm belongs to.
    pub path: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    /// Apply with undecided changes ("Unresolved Changes" / ok "Mark Resolved").
    ApplyUnresolved,
    /// Accept Yours/Theirs over an edited result ("Discard Changes").
    DiscardAccept(Side),
    /// Cancel over an edited result ("Cancel Merge" / ok "Exit").
    CancelMerge,
}

pub struct Panel {
    /// The Conflicts dialog host (vcs.resolveConflicts).
    pub dialog: bool,
    pub active: usize,
    /// `continueWhenResolved` (conflictsUi.tsx:25-32): op armed at dialog open.
    pub continue_when_resolved: Option<&'static str>,
    /// Conflicted-path snapshot from the last status (edge detection).
    pub prev_conflicted: Vec<String>,
    /// A control-operation job is outstanding (refreshNow after, operations.tsx:210).
    pub op_pending: Option<(&'static str, &'static str)>,
    pub op_error: Arc<Mutex<Option<String>>>,
    pub load_inbox: LoadInbox,
    pub accept_inbox: AcceptInbox,
    pub accept_seq: u64,
    pub confirm: Option<Confirm>,
    /// The merge editor whose toolbar/gutter buttons were pressed (the reference's
    /// FOCUSED host, mergeActions.ts setFocusedMergeEditor; the shell keys it per press).
    pub focus_editor: String,
    pub focus_change: usize,
    /// `continueWhenResolved` fired by the cleared edge, drained by poll_all (deferred:
    /// control_operation itself refreshes; calling it inside the refresh re-enters).
    pub auto_continue: Option<&'static str>,
    pub rev: u64,
}

impl Panel {
    pub fn new() -> Self {
        Panel {
            dialog: false,
            active: 0,
            continue_when_resolved: None,
            prev_conflicted: Vec::new(),
            op_pending: None,
            op_error: Arc::new(Mutex::new(None)),
            load_inbox: Arc::new(Mutex::new(None)),
            accept_inbox: Arc::new(Mutex::new(None)),
            accept_seq: 0,
            confirm: None,
            focus_editor: String::new(),
            focus_change: 0,
            auto_continue: None,
            rev: 0,
        }
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

/// `conflictedFiles` (store.ts:148-150): status entries whose effective kind is
/// conflicted, display paths `/`-normalized (sorted as the engine reports them).
pub fn conflicted_files(status: &[ide_vcs::FileStatus]) -> Vec<String> {
    let mut out: Vec<String> = status
        .iter()
        .filter(|f| crate::tree::effective_kind(f.staged, f.unstaged) == Some(crate::tree::VcsKind::Conflicted))
        .map(|f| ch::fpath(f).replace('\\', "/"))
        .collect();
    out.sort();
    out
}

/// The merge tab key (mergeKind.ts:4-12): `merge:${path}`.
pub fn merge_key(path: &str) -> String {
    format!("merge:{path}")
}

pub fn path_from_key(key: &str) -> Option<&str> {
    key.strip_prefix("merge:")
}

// ---------------------------------------------------------------------------
// Flows

/// `showConflictsDialog` (conflictsUi.tsx:34-40): the empty gate notifies and never opens.
pub fn show_conflicts_dialog(s: &mut App) {
    let files = conflicted_files(&s.commit_panel.status);
    if files.is_empty() {
        crate::app::notify_vcs(s, notify::NO_MERGE_CONFLICTS);
        return;
    }
    let op = in_progress(s.commit_panel.branch_operation.as_deref());
    let p = &mut s.conflict_panel;
    p.dialog = true;
    p.active = 0;
    // The [op] effect (:70-72): armed while the dialog is open for a non-merge op.
    p.continue_when_resolved = op.filter(|o| *o != "merge");
    p.rev += 1;
}

/// `dismiss` (:80-83): closed without resolving ⇒ the operation stays stopped.
pub fn dialog_dismiss(s: &mut App) {
    let p = &mut s.conflict_panel;
    p.continue_when_resolved = None;
    p.dialog = false;
    p.rev += 1;
}

/// D-24 (hotfix-6): Escape inside the Conflicts dialog. The reference's Dialog closes on
/// Escape (ui/Dialog.tsx:280 → onClose); the merge editor's confirm (`confirmDialog` over
/// the editor) is a separate Dialog, so the topmost closes ONLY — the same ordering lane as
/// `w13_store_escape_closes_topmost_only`. The card has no text input (list + footer
/// buttons only), so the settings "clear the query first" arm does not apply here.
/// Returns true when the key was consumed (something closed).
pub fn escape(s: &mut App) -> bool {
    let p = &mut s.conflict_panel;
    if p.confirm.is_some() {
        p.confirm = None;
        p.rev += 1;
        return true;
    }
    if p.dialog {
        p.continue_when_resolved = None;
        p.dialog = false;
        p.rev += 1;
        return true;
    }
    false
}

/// `acceptSide` (conflictsUi.tsx:46-64) through the runOp choke point
/// (`spawn_git_op`: console cmd/out/info/err + the success balloon; the failure shape
/// `{title} failed` + git message comes from the adopt lane).
pub fn accept_side(s: &mut App, path: &str, ours: bool) {
    let base = ch::base_name(path).to_string();
    let title = if ours { notify::accept_yours_for(&base) } else { notify::accept_theirs_for(&base) };
    let success = notify::file_resolved(&base);
    let p = path.to_string();
    s.conflict_panel.accept_seq += 1;
    let dir = s.engine.config_dir().to_path_buf();
    let root_abs = s.root_path.replace('/', std::path::MAIN_SEPARATOR_STR);
    let inbox = s.conflict_panel.accept_inbox.clone();
    let console = s.console_log.clone();
    let pending = s.git_pending.clone();
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    crate::stash::log_console(&console, crate::stash::Kind::Cmd, &title);
    let t2 = title.clone();
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result: Result<(), String> = (|| {
            engine.open_project(Path::new(&root_abs))?;
            let v = engine.vcs_conflict_versions(Path::new(&p))?;
            let text = if ours { v.ours } else { v.theirs };
            match text {
                // The file was deleted on that side: resolving means removing it.
                None => engine.fs_delete(Path::new(&p))?,
                Some(t) => engine.write_file_text(Path::new(&p), &t)?,
            }
            engine.vcs_stage(&[PathBuf::from(&p)])?;
            crate::stash::log_console(&console, crate::stash::Kind::Info, &success);
            Ok(())
        })();
        if let Err(e) = &result {
            crate::stash::log_console(&console, crate::stash::Kind::Err, e);
        }
        if let Ok(mut g) = inbox.lock() {
            *g = Some((t2, success, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
    s.conflict_panel.rev += 1;
}

/// Opens (or activates) a merge editor tab (editor kind "merge", mergeKind.ts +
/// index.ts:292-297: title `Merge: ${baseName}`, icon branch).
pub fn open_merge_editor(s: &mut App, path: &str) {
    let key = merge_key(path);
    match s.tabs.find_tab(&key, None) {
        Some((pane_id, tab)) => {
            s.tabs.activate_tab(&pane_id, &tab.id);
        }
        None => {
            let pane = s.tabs.active_pane.clone();
            let input = crate::editor::EditorInput { kind: "merge", key: key.clone(), path: Some(path.to_string()) };
            let opts = crate::editor::OpenOpts { preview: false, activate: true, ..Default::default() };
            s.tabs.open_tab(&pane, input, opts);
            s.nav.push(&format!("merge://{key}"));
        }
    }
    s.conflict_editors.entry(key.clone()).or_insert_with(|| Editor::new(path));
    s.active_doc = None; // not a file tab (title-bar file part falls back)
    crate::app::sync_tab_meta(s);
    load_versions(s, path);
    s.conflict_panel.rev += 1;
}

/// `load()` (MergeEditor.tsx:131-147): vcs_conflict_versions off the UI thread; binary
/// sides surface as the reference's error message.
fn load_versions(s: &mut App, path: &str) {
    let p = path.to_string();
    let dir = s.engine.config_dir().to_path_buf();
    let root_abs = s.root_path.replace('/', std::path::MAIN_SEPARATOR_STR);
    let inbox = s.conflict_panel.load_inbox.clone();
    let pending = s.git_pending.clone();
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result = engine.open_project(Path::new(&root_abs)).and_then(|()| {
            let v = engine.vcs_conflict_versions(Path::new(&p))?;
            if [v.base.as_deref(), v.ours.as_deref(), v.theirs.as_deref()]
                .iter()
                .any(|t| t.is_some_and(|x| x.contains('\0')))
            {
                return Err("Binary files cannot be resolved in the merge editor.".to_string());
            }
            Ok(LoadedVersions { base: v.base, ours: v.ours, theirs: v.theirs, sides: v.sides })
        });
        if let Ok(mut g) = inbox.lock() {
            *g = Some((p.clone(), result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// The deferred continueWhenResolved run (index.ts:196-198): the cleared edge armed it,
/// the NEXT poll executes it (control_operation refreshes the status itself — running it
/// inside the refresh closure would re-enter).
pub fn auto_continue_drain(s: &mut App) -> bool {
    let Some(op) = s.conflict_panel.auto_continue.take() else { return false };
    control_operation(s, "continue", Some(op));
    true
}

/// Adopts loads + accept results (poll lane). True = view dirty.
pub fn conflict_poll(s: &mut App) -> bool {
    let mut dirty = false;
    if let Some((path, result)) = s.conflict_panel.load_inbox.lock().ok().and_then(|mut g| g.take()) {
        dirty = true;
        let auto = merge_auto_apply(s);
        let ed = s.conflict_editors.entry(merge_key(&path)).or_insert_with(|| Editor::new(&path));
        ed.loading = false;
        match result {
            Ok(v) => {
                ed.error = None;
                ed.sides = Some(v.sides);
                ed.deleted_left = v.ours.is_none();
                ed.deleted_right = v.theirs.is_none();
                ed.base = v.base.clone();
                ed.ours = v.ours.clone().unwrap_or_default();
                ed.theirs = v.theirs.clone().unwrap_or_default();
                let (base, changes) = start_merge(
                    &v.ours.unwrap_or_default(),
                    &v.base.unwrap_or_default(),
                    &v.theirs.unwrap_or_default(),
                );
                ed.result = base;
                ed.changes = changes;
                ed.decisions = 0;
                ed.resolved = false;
                ed.active = 0;
                // The autoApply setting mirrors IntelliJ's (MergeEditor.tsx:216-220).
                if auto {
                    if apply_non_conflicting(&mut ed.result, &mut ed.changes, None) {
                        ed.decisions += 1;
                    }
                }
            }
            Err(e) => {
                ed.loaded = true;
                ed.error = Some(e);
            }
        }
        ed.loaded = true;
        s.conflict_panel.rev += 1;
    }
    // Merge tabs the user closed drop their model (the reference unmounts the component).
    let open_keys: Vec<String> = s.conflict_editors.keys().cloned().collect();
    for key in open_keys {
        if s.tabs.find_tab(&key, None).is_none() {
            s.conflict_editors.remove(&key);
            dirty = true;
        }
    }
    if let Some((title, success, result)) = s.conflict_panel.accept_inbox.lock().ok().and_then(|mut g| g.take()) {
        dirty = true;
        match result {
            // runOp success (ops.ts:80-84): the info balloon; the console line was
            // logged on the worker thread IN ORDER before this adopt.
            Ok(()) => {
                crate::app::notify_vcs(s, &success);
            }
            // runOp failure (ops.ts:91-97): `{title} failed` + the message body.
            Err(e) => {
                crate::app::push_notification(
                    s,
                    notify::Request::vcs(notify::Level::Error, notify::op_failed(&title))
                        .body(e)
                        .key(notify::KEY_OPERATION),
                );
            }
        }
        // runOp's finally: refreshNow (ops.ts:101) — the status edge re-derives the
        // banner/balloons through commit_refresh.
        crate::commit::commit_refresh(s);
        crate::app::tree_reload_soon(s);
        crate::app::log_after_git_job(s);
        s.conflict_panel.rev += 1;
    }
    dirty
}

// ---------------------------------------------------------------------------
// Control operation (operations.tsx:153-211)

pub fn control_operation(s: &mut App, control: &'static str, expected: Option<&'static str>) {
    // await refreshNow() first (:154).
    crate::commit::commit_refresh(s);
    let op = in_progress(s.commit_panel.branch_operation.as_deref());
    if op.is_none() || (expected.is_some() && op != expected) {
        // notInProgress (:126-132): info balloon, keyed nothing.
        crate::app::push_notification(s, notify::Request::vcs(notify::Level::Info, notify::none_in_progress(expected)));
        return;
    }
    let opv = op.unwrap();
    let files = conflicted_files(&s.commit_panel.status);
    if control == "continue" && !files.is_empty() {
        // :160-164 warning + open the conflicts dialog.
        crate::app::push_notification(s, notify::Request::vcs(notify::Level::Warning, notify::RESOLVE_BEFORE_CONTINUE));
        show_conflicts_dialog(s);
        return;
    }
    let progress = notify::control_progress(opv, control);
    let success = notify::control_success(opv, control).to_string();
    let label = format!("{} failed", notify::control_label(opv, control));
    // The runGitOperation prelude (ops.ts:385-405): guard, sticky progress balloon +
    // Cancel, the status-bar task. The guard reads the AUTHORITATIVE job counter (the
    // recomputed remoteBusy lags one frame behind a job's falling edge - the
    // auto-continue fires in the SAME poll the accept adopted).
    if s.git_pending.load(Ordering::SeqCst) > 0 || s.commit_panel.busy {
        crate::app::push_notification(s, notify::Request::vcs(notify::Level::Warning, notify::ANOTHER_GIT_BUSY));
        return;
    }
    crate::app::push_notification(
        s,
        notify::Request::vcs(notify::Level::Info, notify::progress_title(progress))
            .key(notify::KEY_OPERATION)
            .sticky(true)
            .action(notify::Action { label: "Cancel".into(), run: notify::ActionRun::CancelGit }),
    );
    crate::app::push_task(s, progress);
    let kind = control;
    let err_slot = s.conflict_panel.op_error.clone();
    let console = s.console_log.clone();
    let dir = s.engine.config_dir().to_path_buf();
    let root_abs = s.root_path.replace('/', std::path::MAIN_SEPARATOR_STR);
    s.conflict_panel.op_pending = Some((opv, control));
    let pending = s.git_pending.clone();
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    s.commit_remote_busy = true;
    crate::stash::log_console(&console, crate::stash::Kind::Cmd, &format!("git {}", describe_op(opv, control)));
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result: Result<(), String> = (|| {
            engine.open_project(Path::new(&root_abs))?;
            engine.vcs_op_run(kind, &|line: String| {
                crate::stash::log_console(&console, crate::stash::Kind::Out, &line);
            })
        })();
        if let Err(e) = &result {
            if let Ok(mut g) = err_slot.lock() {
                *g = Some(e.clone());
            }
        } else {
            crate::stash::log_console(&console, crate::stash::Kind::Info, &success);
        }
        drop(label);
        pending.fetch_sub(1, Ordering::SeqCst);
    });
    s.conflict_panel.rev += 1;
}

/// `describeOperation` (ops.ts:148-152): the console cmd line of vcs_operation.
fn describe_op(op: &str, control: &str) -> String {
    match (op, control) {
        (_, "abort") => format!("{op} --abort"),
        (_, "skip") => format!("{op} --skip"),
        (_, "continue") => format!("{op} --continue"),
        ("merge", "commit") => "commit".to_string(),
        _ => op.to_string(),
    }
}

/// Adopts a finished control job (poll_all): the refreshNow + balloon tail.
pub fn control_poll(s: &mut App) -> bool {
    let Some((op, control)) = s.conflict_panel.op_pending else { return false };
    if s.git_pending.load(Ordering::SeqCst) > 0 {
        return false;
    }
    s.conflict_panel.op_pending = None;
    s.commit_remote_busy = false;
    let err = s.conflict_panel.op_error.lock().ok().and_then(|mut g| g.take());
    let success = notify::control_success(op, control);
    match err {
        None => {
            crate::app::push_notification(
                s,
                notify::Request::vcs(notify::Level::Info, success.to_string()).key(notify::KEY_OPERATION),
            );
        }
        Some(e) => {
            // conflictsInstead (operations.tsx:119-124): refresh already done; conflicts
            // now non-empty ⇒ open the dialog INSTEAD of the error balloon.
            let files = conflicted_files(&s.commit_panel.status);
            crate::app::expire_notice(s, notify::KEY_OPERATION);
            if !files.is_empty() && control != "abort" {
                show_conflicts_dialog(s);
            } else {
                crate::app::push_notification(
                    s,
                    notify::Request::vcs(
                        notify::Level::Error,
                        format!("{} failed", notify::control_label(op, control)),
                    )
                    .body(e)
                    .key(notify::KEY_OPERATION),
                );
            }
        }
    }
    crate::commit::commit_refresh(s);
    crate::app::tree_reload_soon(s);
    crate::app::log_after_git_job(s);
    true
}

// ---------------------------------------------------------------------------
// Conflict edge notifications (index.ts:180-215) — called from commit_refresh

/// The applyStatus edge hook (store.ts:240-247): appeared ⇒ sticky warning; cleared ⇒
/// expire + (auto-continue | the resolved balloon with Continue/Abort).
pub fn status_edge(s: &mut App) {
    let files = conflicted_files(&s.commit_panel.status);
    let before_empty = s.conflict_panel.prev_conflicted.is_empty();
    // The edge consumed: assign FIRST (control_operation below re-enters commit_refresh).
    s.conflict_panel.prev_conflicted = files.clone();
    if before_empty && !files.is_empty() {
        let names: Vec<String> = files.iter().map(|p| ch::base_name(p).to_string()).collect();
        crate::app::push_notification(
            s,
            notify::Request::vcs(notify::Level::Warning, notify::MERGE_CONFLICTS)
                .body(notify::conflicts_body(&names))
                .key(notify::KEY_CONFLICTS)
                .sticky(true)
                .action(notify::Action::runs("Resolve\u{2026}", "vcs.resolveConflicts")),
        );
    } else if !before_empty && files.is_empty() {
        // expire + the resolved balloon / auto-continue.
        crate::app::expire_notice(s, notify::KEY_CONFLICTS);
        let op = in_progress(s.commit_panel.branch_operation.as_deref());
        let armed = s.conflict_panel.continue_when_resolved.take();
        if let (Some(o), Some(a)) = (op, armed) {
            if o == a {
                // takeContinueWhenResolved (index.ts:196-198): DEFERRED — control_operation
                // itself refreshes; calling it from inside this refresh re-enters.
                s.conflict_panel.auto_continue = Some(o);
            }
        } else if let Some(o) = op {
            let actions = if o == "merge" {
                vec![
                    notify::Action::runs("Commit\u{2026}", "vcs.commit"),
                    notify::Action::runs(&notify::control_label(o, "abort"), banner_control_id(o, "abort")),
                ]
            } else {
                vec![
                    notify::Action::runs(&notify::control_label(o, "continue"), banner_control_id(o, "continue")),
                    notify::Action::runs(&notify::control_label(o, "abort"), banner_control_id(o, "abort")),
                ]
            };
            crate::app::push_notification(
                s,
                notify::Request::vcs(notify::Level::Info, notify::ALL_CONFLICTS_RESOLVED)
                    .key(notify::KEY_CONFLICTS)
                    .sticky(true)
                    .actions(actions),
            );
        }
        // The dialog's auto-close (conflictsUi.tsx:75-78): files hit 0 with a non-merge op.
        if op.is_some_and(|o| o != "merge") && s.conflict_panel.dialog {
            s.conflict_panel.dialog = false;
        }
    }
    s.conflict_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// Merge editor actions

fn editor_mut<'a>(s: &'a mut App, path_key: &str) -> Option<&'a mut Editor> {
    s.conflict_editors.get_mut(path_key)
}

fn path_of_key(key: &str) -> String {
    path_from_key(key).unwrap_or("").to_string()
}

/// Runs a model action over all / one change and bumps the counters.
fn run_model(s: &mut App, key: &str, what: ModelAction) {
    let Some(ed) = editor_mut(s, key) else { return };
    if ed.error.is_some() || ed.resolved || !ed.loaded {
        return;
    }
    let changed = match what {
        ModelAction::ApplyNon(side) => apply_non_conflicting(&mut ed.result, &mut ed.changes, side),
        ModelAction::Simple => resolve_simple(&mut ed.result, &mut ed.changes),
        ModelAction::Revert => revert_resolved(&mut ed.result, &mut ed.changes),
        ModelAction::One { index, action } => {
            let c = ed.changes.get(index).cloned();
            match c {
                None => false,
                Some(c) => {
                    let plan = match action {
                        OneAction::Accept(side) => plan_accept(&ed.result, &c, index, side, false),
                        OneAction::Ignore(side) => Some(plan_ignore(&c, index, side)),
                        OneAction::Auto => plan_auto(&c, index, None, &ed.result),
                    };
                    match plan {
                        Some(p) => apply_plans(&mut ed.result, &mut ed.changes, std::slice::from_ref(&p)),
                        None => false,
                    }
                }
            }
        }
    };
    if changed {
        ed.decisions += 1;
    }
    s.conflict_panel.rev += 1;
}

#[derive(Clone, Copy)]
enum ModelAction {
    ApplyNon(Option<Side>),
    Simple,
    Revert,
    One { index: usize, action: OneAction },
}

#[derive(Clone, Copy)]
enum OneAction {
    Accept(Side),
    Ignore(Option<Side>),
    Auto,
}

pub fn close_merge_tab(s: &mut App, key: &str) {
    if let Some((pane_id, tab)) = s.tabs.find_tab(key, None) {
        s.tabs.close_tab(&pane_id, &tab.id);
    }
    s.conflict_editors.remove(key);
    crate::app::sync_tab_meta(s);
}

/// The footer Cancel / the resolved-placeholder Close.
pub fn merge_cancel(s: &mut App, key: &str) {
    let modified = s.conflict_editors.get(key).is_some_and(|e| e.modified());
    if modified {
        s.conflict_panel.confirm = Some(Confirm { kind: ConfirmKind::CancelMerge, path: path_of_key(key) });
        s.conflict_panel.rev += 1;
        return;
    }
    close_merge_tab(s, key);
}

/// Compare Contents targets (MergeEditor.tsx:504-515 + mergeMenus): open the W6 diff on
/// fixed-text sides labelled by the pane titles.
pub fn merge_compare(s: &mut App, key: &str, target: &'static str) {
    let Some(ed) = s.conflict_editors.get(key) else { return };
    let (titles_y, titles_t) = merge_titles(ed.sides.as_ref());
    let path = path_of_key(key);
    let side =
        |label: &str, text: &str| crate::diff::DiffSide::Text { text: text.to_string(), label: label.to_string() };
    let (left, right) = match target {
        "yoursResult" => (side(&titles_y, &ed.ours), side("Result", &ed.result)),
        "resultTheirs" => (side("Result", &ed.result), side(&titles_t, &ed.theirs)),
        "yoursTheirs" => (side(&titles_y, &ed.ours), side(&titles_t, &ed.theirs)),
        "baseYours" => (side("Base", ed.base.as_deref().unwrap_or("")), side(&titles_y, &ed.ours)),
        "baseResult" => (side("Base", ed.base.as_deref().unwrap_or("")), side("Result", &ed.result)),
        "baseTheirs" => (side("Base", ed.base.as_deref().unwrap_or("")), side(&titles_t, &ed.theirs)),
        _ => return,
    };
    let data = crate::diff::DiffData {
        path,
        left,
        right,
        line: None,
        line_side: None,
        title: None,
        reveal: None,
        embedded: false,
        mode: None,
        chain: Vec::new(),
    };
    crate::app::open_diff(s, data, false, true, true);
}

// ---------------------------------------------------------------------------
// The autoApply setting (MergeEditor.tsx:77-92; localStorage → recents dir, D-22)

pub fn merge_auto_apply(s: &App) -> bool {
    let f = s.engine.config_dir().join("merge-settings.json");
    std::fs::read_to_string(f)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("autoApplyNonConflicting").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

pub fn set_merge_auto_apply(s: &mut App, on: bool) {
    let f = s.engine.config_dir().join("merge-settings.json");
    let v = serde_json::json!({ "autoApplyNonConflicting": on });
    let _ = std::fs::write(f, v.to_string());
    s.conflict_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// The view pieces

/// `OperationBanner` (operations.tsx:214-247): role=status, warning icon on conflicts else
/// branch, the title+suffix text, then the Resolve…/short control link-buttons. Mounted
/// above BOTH change trees (CommitView.tsx:664; the Git window shares the body).
pub fn banner_el(s: &App, k: &Kit, kp: &str) -> Option<El> {
    let conflicts = conflicted_files(&s.commit_panel.status).len();
    let head = s.commit_panel.branch_head.clone();
    let b = banner(s.commit_panel.branch_operation.as_deref(), head.as_deref(), conflicts, s.commit_remote_busy)?;
    let t = theme::tokens();
    let mut el = row()
        .key(format!("{kp}-opbanner"))
        .role("status")
        .label(b.aria.clone())
        .w_full()
        .min_h(28.0)
        .shrink()
        .items_center()
        .gap(6.0)
        .pl(8.0)
        .pr(8.0)
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(icon(if b.icon_warning { &icons::WARNING } else { &icons::BRANCH }, 14.0).color(if b.icon_warning {
            t.warning
        } else {
            t.fg_muted
        }))
        .child(
            text(format!("{}{}", b.title, b.suffix))
                .key(format!("{kp}-opbanner-text"))
                .font(k.ty.ui)
                .color(t.fg_strong)
                .label(format!("{}{}", b.title, b.suffix)),
        );
    for link in &b.links {
        let id = link.id.to_string();
        let label = link.label.clone();
        let key = format!("{kp}-opbanner-{}", id.replace('.', "-"));
        let mut l = text(label.clone())
            .key(key)
            .role("button")
            .label(label.clone())
            .font(k.ty.ui)
            .color(if link.disabled { t.fg_faint } else { t.link })
            .label(label);
        if link.disabled {
            l = l.aria_disabled(true);
        } else {
            l = l.hover(t.bg_toolbar_hover).on_press(move |a: &mut App, tx: &mut rune::Tx| {
                crate::app::dispatch(a, &id, tx);
            });
        }
        el = el.child(l);
    }
    Some(el)
}

/// `conflictBanner.ts:13-28`: the editor banner contribution (id vcs.conflict, order -5)
/// for a CONFLICTED file: warning icon, "File has unresolved merge conflicts" + the one
/// link "Resolve conflicts…" running openMergeEditor(file) (:25). The shell stacks it
/// above the document banner (Banner.tsx renders contributions over the built-ins).
pub fn editor_banner_el(s: &App, k: &Kit, path: &str) -> Option<El> {
    let conflicted = s.commit_panel.status.iter().any(|f| {
        crate::tree::effective_kind(f.staged, f.unstaged) == Some(crate::tree::VcsKind::Conflicted) && {
            let p = ch::fpath(f).replace('\\', "/");
            p == path || crate::changes::strip_slash(&p) == path
        }
    });
    if !conflicted {
        return None;
    }
    let t = theme::tokens();
    let p = path.to_string();
    Some(
        row()
            .key("editor-conflict-banner")
            .role("status")
            .label(notify::FILE_HAS_CONFLICTS.to_string())
            .w_full()
            .min_h(28.0)
            .shrink()
            .items_center()
            .gap(8.0)
            .pl(12.0)
            .pr(12.0)
            .fill(t.bg_elev)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .child(icon(&icons::WARNING, 14.0).color(t.warning))
            .child(
                text(notify::FILE_HAS_CONFLICTS.to_string())
                    .key("editor-conflict-text")
                    .font(k.ty.ui)
                    .color(t.fg_strong)
                    .label(notify::FILE_HAS_CONFLICTS.to_string()),
            )
            .child(
                text(notify::RESOLVE_CONFLICTS_ELL.to_string())
                    .key("editor-conflict-resolve")
                    .role("button")
                    .font(k.ty.ui)
                    .color(t.link)
                    .label(notify::RESOLVE_CONFLICTS_ELL.to_string())
                    .hover(t.bg_toolbar_hover)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        let p = p.clone();
                        open_merge_editor(a, &p);
                    }),
            ),
    )
}

/// The title-bar Merge/Rebase widget (MergeRebaseWidget.tsx:28-63): icon-only 16px
/// buttons, aria group "Merge conflicts".
pub fn widget_el(s: &App, k: &Kit) -> Option<El> {
    let op = in_progress(s.commit_panel.branch_operation.as_deref());
    let conflicts = conflicted_files(&s.commit_panel.status).len();
    if op.is_none() && conflicts == 0 {
        return None;
    }
    let busy = s.commit_remote_busy;
    let mut g = row().key("title-merge-widget").role("group").label("Merge conflicts").items_center().gap(4.0).shrink();
    if conflicts > 0 {
        g = g.child(widget_button(
            "title-widget-merge-resolve",
            "Resolve Conflicts\u{2026}",
            &icons::CHECK,
            busy,
            k,
            "vcs.resolveConflicts",
        ));
    }
    if let Some(o) = op {
        if o != "merge" && conflicts == 0 {
            g = g.child(widget_button(
                "title-widget-merge-continue",
                &notify::control_label(o, "continue"),
                &icons::CHECK,
                busy,
                k,
                banner_control_id(o, "continue"),
            ));
        }
        g = g.child(widget_button(
            "title-widget-merge-abort",
            &notify::control_label(o, "abort"),
            &icons::STOP,
            busy,
            k,
            banner_control_id(o, "abort"),
        ));
    }
    Some(g)
}

fn widget_button(key: &str, label: &str, glyph: &'static rune::Icon, disabled: bool, _k: &Kit, id: &'static str) -> El {
    let t = theme::tokens();
    let mut el = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .w(22.0)
        .h(22.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(icon(glyph, 16.0).color(if disabled { t.fg_faint } else { t.fg_muted }));
    if disabled {
        el = el.aria_disabled(true);
    } else {
        let sid = id.to_string();
        el = el.hover(t.bg_toolbar_hover).on_press(move |a: &mut App, tx: &mut rune::Tx| {
            crate::app::dispatch(a, &sid, tx);
        });
    }
    el
}

// ---------------------------------------------------------------------------
// The Conflicts dialog (conflictsUi.tsx:66-170)

/// The dialog card: title "Conflicts", width 600, header + list + footer buttons
/// [conclude?] Accept Yours | Accept Theirs | Merge… | Close, footerStart = operationTitle.
fn conflicts_dialog(s: &App, k: &Kit) -> Option<El> {
    if !s.conflict_panel.dialog {
        return None;
    }
    let t = theme::tokens();
    let files = conflicted_files(&s.commit_panel.status);
    let op = in_progress(s.commit_panel.branch_operation.as_deref());
    let head = s.commit_panel.branch_head.clone();
    let n = files.len();
    let header = notify::conflict_files_header(n);
    let cur_idx = if n == 0 { None } else { Some(s.conflict_panel.active.min(n - 1)) };
    let cur_path = cur_idx.map(|i| files[i].clone());
    // conclude (files.length===0 && op): merge ⇒ "Commit…" default; else Continue <Noun>.
    let conclude: Option<(&'static str, &'static str)> = match (op, n) {
        (Some(o), 0) => {
            if o == "merge" {
                Some(("Commit\u{2026}", "vcs.commit"))
            } else {
                // controlLabel(op,"continue") is dynamic; dispatch id is the banner one.
                Some(("continue", banner_control_id(o, "continue")))
            }
        }
        _ => None,
    };
    let conclude_label = match op {
        Some(o) if n == 0 && o != "merge" => notify::control_label(o, "continue"),
        _ => conclude.map(|(l, _)| l.to_string()).unwrap_or_default(),
    };
    let mut footer = row().key("cf-footer").gap(8.0).justify_end();
    if let Some((_, id)) = conclude {
        let sid = id.to_string();
        footer = footer.child(
            theme::dialog_button(&conclude_label)
                .variant(ButtonVariant::Submit)
                .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                    dialog_dismiss(a);
                    crate::app::dispatch(a, &sid, tx);
                })
                .build(k)
                .key("cf-conclude"),
        );
    }
    let ours = cur_path.clone();
    let theirs = cur_path.clone();
    let mrg = cur_path.clone();
    footer = footer
        .child({
            let mut b = theme::dialog_button("Accept Yours")
                .variant(ButtonVariant::Ghost)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    if let Some(p) = &ours {
                        accept_side(a, p, true);
                    }
                })
                .build(k)
                .key("cf-accept-yours");
            if cur_path.is_none() {
                b = b.aria_disabled(true);
            }
            b
        })
        .child({
            let mut b = theme::dialog_button("Accept Theirs")
                .variant(ButtonVariant::Ghost)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    if let Some(p) = &theirs {
                        accept_side(a, p, false);
                    }
                })
                .build(k)
                .key("cf-accept-theirs");
            if cur_path.is_none() {
                b = b.aria_disabled(true);
            }
            b
        })
        .child({
            // "Merge…" role default when no conclude button (autofocus default there).
            let mut b = theme::dialog_button("Merge\u{2026}")
                .variant(if conclude.is_some() { ButtonVariant::Ghost } else { ButtonVariant::Submit })
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    let Some(p) = &mrg else { return };
                    let p = p.clone();
                    a.conflict_panel.dialog = false;
                    a.conflict_panel.continue_when_resolved = None;
                    open_merge_editor(a, &p);
                })
                .build(k)
                .key("cf-merge");
            if cur_path.is_none() {
                b = b.aria_disabled(true);
            }
            b
        })
        .child(
            theme::dialog_button("Close")
                .variant(ButtonVariant::Ghost)
                .on_press(dialog_dismiss_f)
                .build(k)
                .key("cf-close"),
        );
    // The list: rows keyed conflicted-file-<i>, 22px, file icon + base (--vcs-conflict)
    // + dir muted (conflictsUi.tsx:138-166, rowHeight 22).
    let mut list = col()
        .key("cf-list")
        .role("listbox")
        .label("Conflicted files")
        .focusable(true)
        .tab_index(0)
        .h(240.0)
        .shrink()
        .w_full()
        .scroll(ScrollSpec::default())
        .pl(14.0)
        .pr(14.0)
        .on_key(|a: &mut App, ev: &KeyEvent, _tx: &mut rune::Tx| conflicts_key(a, ev));
    if files.is_empty() {
        list = list.child(text("No conflicts").key("cf-empty").font(k.ty.ui).color(t.fg_subtle).label("No conflicts"));
    } else {
        let mut rows = Vec::new();
        for (i, f) in files.iter().enumerate() {
            let base = ch::base_name(f).to_string();
            let dir = ch::dir_name(&ch::rel_to(&s.root_path.replace('\\', "/"), &f.replace('\\', "/")));
            let act = i == cur_idx.unwrap_or(usize::MAX);
            let path = f.clone();
            let dbl = f.clone();
            let mut r = row()
                .key(format!("conflicted-file-{i}"))
                .role("option")
                .label(format!("{base} {dir}"))
                .a11y_selected(act)
                .w_full()
                .h(22.0)
                .shrink()
                .items_center()
                .gap(6.0)
                .fill(if act { t.bg_selected } else { rune::Color::TRANSPARENT })
                .hover(t.bg_toolbar_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    a.conflict_panel.active = i.min(1_000_000);
                    a.conflict_panel.rev += 1;
                })
                .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    let p = dbl.clone();
                    a.conflict_panel.dialog = false;
                    open_merge_editor(a, &p);
                });
            let icon_name = tree_file_icon(&base);
            r = r.child(icon(icon_name, 14.0).color(t.fg_muted));
            r = r.child(
                text(base.clone())
                    .key(format!("conflicted-file-{i}-name"))
                    .font(k.ty.ui)
                    .color(t.vcs_conflict)
                    .label(base),
            );
            if !dir.is_empty() {
                r = r.child(
                    text(dir.clone())
                        .key(format!("conflicted-file-{i}-dir"))
                        .font(k.ty.small)
                        .color(t.fg_subtle)
                        .label(dir)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                );
            }
            rows.push(r);
            let _ = path;
        }
        list = list.children(rows);
    }
    let footer_hint = match op {
        Some(o) => notify::operation_title(o, head.as_deref()),
        None => String::new(),
    };
    let footer_start = row()
        .key("cf-footerstart")
        .shrink()
        .child(text(footer_hint.clone()).key("cf-op-hint").font(k.ty.small).color(t.fg_subtle).label(footer_hint));
    Some(
        col()
            .key("conflicts-dialog")
            .role("dialog")
            .label("Conflicts")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| dialog_dismiss(a))
            .child(
                col()
                    .key("conflicts-card")
                    .w(600.0)
                    .shrink()
                    .gap(8.0)
                    .padding(14.0)
                    // Hotfix-14 AUDIT #10: titled centered dialog = --radius-dialog 10
                    // (Dialog.module.css:29-31; tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                    .child(
                        text("Conflicts")
                            .key("conflicts-title")
                            .font(k.ty.ui_medium)
                            .color(t.fg_strong)
                            .label("Conflicts"),
                    )
                    .child(text(header.clone()).key("cf-header").font(k.ty.ui).color(t.fg_secondary).label(header))
                    .child(list)
                    .child(row().key("cf-footrow").w_full().gap(8.0).items_center().child(footer_start).child(footer)),
            ),
    )
}

fn dialog_dismiss_f(a: &mut App) {
    dialog_dismiss(a);
}

/// List keyboard (:138-166, ui/List.tsx): ↑/↓ move the active row, Enter activates
/// (open the merge editor for it).
pub fn conflicts_key(s: &mut App, ev: &KeyEvent) -> bool {
    let n = conflicted_files(&s.commit_panel.status).len();
    if n == 0 {
        return false;
    }
    match ev.key {
        Key::Down => s.conflict_panel.active = (s.conflict_panel.active + 1).min(n - 1),
        Key::Up => s.conflict_panel.active = s.conflict_panel.active.saturating_sub(1),
        Key::Home => s.conflict_panel.active = 0,
        Key::End => s.conflict_panel.active = n - 1,
        Key::Enter => {
            let files = conflicted_files(&s.commit_panel.status);
            let Some(p) = files.get(s.conflict_panel.active.min(n - 1)).cloned() else { return true };
            s.conflict_panel.dialog = false;
            open_merge_editor(s, &p);
            s.conflict_panel.rev += 1;
            return true;
        }
        _ => return false,
    }
    s.conflict_panel.rev += 1;
    true
}

fn tree_file_icon(name: &str) -> &'static rune::Icon {
    crate::fileicons::by_name().get(crate::tree::file_icon_name(name)).copied().unwrap_or(&crate::fileicons::FT_FILE)
}

// ---------------------------------------------------------------------------
// The merge editor tab (MergeEditor.tsx)

/// Is the ACTIVE tab a merge editor? Returns its key.
pub fn active_merge_key(s: &App) -> Option<String> {
    let tab = s.tabs.active_tab()?;
    (tab.input.kind == "merge").then(|| tab.input.key.clone())
}

/// The merge host (editor_host arm): toolbar + labels + 3 columns of keyed text rows +
/// per-change decision buttons + footer. D-20: rows not CodeEditor panes.
pub fn merge_view(s: &App, k: &Kit, key: &str, layer: &mut Vec<El>) -> Option<El> {
    let ed = s.conflict_editors.get(key)?;
    let t = theme::tokens();
    let mut col_el = col()
        .key("merge-host")
        .role("region")
        .label(format!("Merge {}", ch::base_name(&ed.path)))
        .grow(1.0)
        .min_h(0.0)
        .w_full();
    let (tyours, ttheirs) = merge_titles(ed.sides.as_ref());
    // Error state (:559-565): the message + Retry (merge.reload).
    if let Some(e) = &ed.error {
        let k2 = key.to_string();
        col_el = col_el.child(text(e.clone()).key("merge-error").font(k.ty.ui).color(t.danger).label(e.clone())).child(
            theme::dialog_button("Retry")
                .variant(ButtonVariant::Ghost)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| open_merge_editor(a, &path_of_key(&k2)))
                .build(k)
                .key("merge-retry"),
        );
        return Some(col_el);
    }
    if ed.resolved {
        // Resolved placeholder (:567-576): "<base> has been resolved and staged." +
        // Open File / Close.
        let base = ch::base_name(&ed.path).to_string();
        let msg = notify::resolved_and_staged(&base);
        let k3 = key.to_string();
        let path = ed.path.clone();
        col_el = col_el
            .child(text(msg.clone()).key("merge-resolved-msg").font(k.ty.ui).color(t.fg_strong).label(msg))
            .child(
                row()
                    .gap(8.0)
                    .child(
                        theme::dialog_button("Open File")
                            .variant(ButtonVariant::Ghost)
                            .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                                let p = path.clone();
                                crate::app::open_editor(a, &p, false, true);
                            })
                            .build(k)
                            .key("merge-open-file"),
                    )
                    .child(
                        theme::dialog_button("Close")
                            .variant(ButtonVariant::Ghost)
                            .on_press(move |a: &mut App, _tx: &mut rune::Tx| close_merge_tab(a, &k3))
                            .build(k)
                            .key("merge-close-tab"),
                    ),
            );
        return Some(col_el);
    }
    // [toolbar] role=toolbar aria "Merge" (MergeToolbar.tsx:20-68), exact order.
    let sm = ed.summary();
    let tb = row()
        .key("merge-toolbar")
        .role("toolbar")
        .label("Merge")
        .h(28.0)
        .shrink()
        .w_full()
        .items_center()
        .gap(2.0)
        .pl(6.0)
        .child(mt_button(s, k, key, "merge-prev", "Previous Change", &icons::ARROW_UP, true, "merge.prevDifference"))
        .child(mt_button(s, k, key, "merge-next", "Next Change", &icons::ARROW_DOWN, true, "merge.nextDifference"))
        .child(sep(&t))
        .child(mt_button(
            s,
            k,
            key,
            "merge-apply-left",
            "Apply Non-Conflicting Changes from the Left Side",
            &icons::ARROW_LEFT,
            sm.left,
            "merge.applyLeft",
        ))
        .child(mt_button(
            s,
            k,
            key,
            "merge-apply-all",
            "Apply All Non-Conflicting Changes",
            &icons::CHECK,
            sm.all,
            "merge.applyAll",
        ))
        .child(mt_button(
            s,
            k,
            key,
            "merge-apply-right",
            "Apply Non-Conflicting Changes from the Right Side",
            &icons::ARROW_RIGHT,
            sm.right,
            "merge.applyRight",
        ))
        .child(mt_button(
            s,
            k,
            key,
            "merge-resolve-simple",
            "Resolve Simple Conflicts",
            &icons::DIFF,
            sm.simple,
            "merge.resolveSimple",
        ))
        .child(mt_button(
            s,
            k,
            key,
            "merge-revert",
            "Revert Conflict Resolution",
            &icons::REVERT,
            sm.revert,
            "merge.revert",
        ))
        .child(sep(&t))
        .child(mt_button_menu(s, k, key, "merge-compare", "Compare Contents", &icons::DIFF, true, "merge.compare"))
        .child({
            // [text] statusText: --fg-subtle when done (styles.status/statusDone css:24-35).
            let txt = notify::merge_status_text(sm.pending, sm.conflicts);
            text(txt.clone())
                .key("merge-status")
                .font(k.ty.small)
                .color(if sm.pending == 0 { t.fg_subtle } else { t.fg_secondary })
                .label(txt)
                .ml(8.0)
        })
        .child(mt_button(s, k, key, "merge-reload", "Reload from Disk", &icons::REFRESH, true, "merge.reload"))
        .child(mt_button_menu(s, k, key, "merge-settings", "Settings", &icons::SETTINGS, true, "merge.settings"));
    col_el = col_el.child(tb);
    if !ed.loaded {
        col_el = col_el.child(
            text("Loading\u{2026}").key("merge-loading").font(k.ty.ui).color(t.fg_subtle).label("Loading\u{2026}"),
        );
        return Some(col_el);
    }
    // [labels] row (:581-587): yours | Result | theirs.
    col_el = col_el.child(
        row()
            .key("merge-labels")
            .w_full()
            .shrink()
            .child(pane_label(s, k, "merge-yours-label", &tyours, 1.0))
            .child(pane_label(s, k, "merge-result-label", "Result", 1.0))
            .child(pane_label(s, k, "merge-theirs-label", &ttheirs, 1.0)),
    );
    // The three panes: side panes render their full text as rows; the result pane
    // interleaves per-change decision button rows (D-20 gutter equivalent).
    let panes = row()
        .key("merge-panes")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(pane_text(s, k, "merge-pane-yours", "Your version", &ed.ours, 1.0, None))
        .child(pane_result(s, k, key, &ed.result, &ed.changes, ed.active, 1.0))
        .child(pane_text(s, k, "merge-pane-theirs", "Theirs", &ed.theirs, 1.0, None));
    col_el = col_el.child(panes);
    // [footer] MergeFooter (:70-91): [Accept Yours, Accept Theirs] … [Cancel, Apply].
    let k4 = key.to_string();
    let k5 = key.to_string();
    let k6 = key.to_string();
    let k7 = key.to_string();
    col_el = col_el.child(
        row()
            .key("merge-footer")
            .h(38.0)
            .shrink()
            .w_full()
            .items_center()
            .justify_end()
            .gap(8.0)
            .pl(12.0)
            .pr(12.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
            .child(
                theme::dialog_button("Accept Yours")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| footer_accept(a, &k4, LEFT))
                    .build(k)
                    .key("merge-accept-yours"),
            )
            .child(
                theme::dialog_button("Accept Theirs")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| footer_accept(a, &k5, RIGHT))
                    .build(k)
                    .key("merge-accept-theirs"),
            )
            .child(
                theme::dialog_button("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| merge_cancel(a, &k6))
                    .build(k)
                    .key("merge-cancel"),
            )
            .child(
                theme::dialog_button("Apply")
                    .variant(ButtonVariant::Submit)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| merge_apply(a, &k7))
                    .build(k)
                    .key("merge-apply"),
            ),
    );
    // The Compare / Settings menus (overlays on top).
    compare_menu(s, k, layer, &ed.compare_menu);
    settings_menu(s, k, layer, &ed.settings_menu);
    Some(col_el)
}

fn pane_label(_s: &App, k: &Kit, key: &str, label: &str, grow: f32) -> El {
    let t = theme::tokens();
    text(label.to_string())
        .key(key)
        .font(k.ty.small)
        .color(t.fg_muted)
        .label(label.to_string())
        .grow(grow)
        .min_w(0.0)
        .h(20.0)
        .shrink()
        .pl(8.0)
}

fn sep(t: &theme::Tokens) -> El {
    row().w(1.0).h(16.0).shrink().ml(4.0).mr(4.0).fill(t.border)
}

fn mt_button(
    _s: &App,
    _k: &Kit,
    key: &str,
    bkey: &str,
    title: &str,
    glyph: &'static rune::Icon,
    enabled: bool,
    action: &'static str,
) -> El {
    let t = theme::tokens();
    let id = action.to_string();
    let k2 = key.to_string();
    let mut el = row()
        .key(bkey.to_string())
        .role("button")
        .label(title.to_string())
        .help(title.to_string())
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(icon(glyph, 14.0).color(if enabled { t.fg_muted } else { t.fg_faint }));
    if enabled {
        el = el.hover(t.bg_toolbar_hover).on_press(move |a: &mut App, tx: &mut rune::Tx| {
            // merge.* ids run against THIS instance (the host key travels via a slot).
            a.conflict_panel.focus_editor = k2.clone();
            crate::app::dispatch(a, &id, tx);
        });
    } else {
        el = el.aria_disabled(true);
    }
    el
}

fn mt_button_menu(
    _s: &App,
    _k: &Kit,
    _key: &str,
    bkey: &str,
    title: &str,
    glyph: &'static rune::Icon,
    _enabled: bool,
    _action: &'static str,
) -> El {
    // The Compare/Settings buttons only toggle their menus (the mergeMenus rows are the
    // commands; MergeEditor.tsx:504-535).
    let t = theme::tokens();
    let bk = bkey.to_string();
    row()
        .key(bkey.to_string())
        .role("button")
        .label(title.to_string())
        .help(title.to_string())
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(icon(glyph, 14.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            let Some(k2) = active_merge_key(a) else { return };
            let Some(ed) = a.conflict_editors.get_mut(&k2) else { return };
            if bk == "merge-compare" {
                ed.compare_menu.toggle();
                ed.settings_menu.close();
            } else {
                ed.settings_menu.toggle();
                ed.compare_menu.close();
            }
            a.conflict_panel.rev += 1;
        })
}

/// A side pane: its full text as read-only rows (D-20).
fn pane_text(_s: &App, k: &Kit, key: &str, aria: &str, text_content: &str, grow: f32, _anchor: Option<usize>) -> El {
    let t = theme::tokens();
    let mut col_el = col()
        .key(key.to_string())
        .role("region")
        .label(aria.to_string())
        .grow(grow)
        .min_w(0.0)
        .min_h(0.0)
        .fill(t.bg_app)
        .scroll(ScrollSpec::default());
    for (i, line) in text_content.split('\n').enumerate() {
        if i > 400 {
            break;
        }
        col_el = col_el.child(
            text(line.to_string())
                .key(format!("{key}-{i}"))
                .font(k.ty.mono)
                .color(t.fg_secondary)
                .label(line.to_string()),
        );
    }
    col_el
}

/// The result pane: text rows with per-change decision buttons at the change start
/// (accept-arrow + ignore cross per mergeGutters:61-115, flattened into the flow).
fn pane_result(_s: &App, k: &Kit, key: &str, result: &str, changes: &[Change], active: usize, grow: f32) -> El {
    let t = theme::tokens();
    let mut col_el = col()
        .key("merge-pane-result")
        .role("region")
        .label("Result")
        .grow(grow)
        .min_w(0.0)
        .min_h(0.0)
        .border_sides([0.0, 1.0, 0.0, 1.0], t.border)
        .scroll(ScrollSpec::default());
    // Map char offset → line index of the result.
    let lines: Vec<&str> = result.split('\n').collect();
    let mut offsets = Vec::with_capacity(lines.len());
    let mut acc = 0usize;
    for l in &lines {
        offsets.push(acc);
        acc += l.chars().count() + 1;
    }
    let line_of = |pos: usize| -> usize {
        match offsets.binary_search(&pos) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    };
    let mut by_line: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (ci, c) in changes.iter().enumerate() {
        by_line.entry(line_of(c.from)).or_insert(ci);
    }
    for (i, line) in lines.iter().enumerate() {
        let mut row_el = row().key(format!("merge-result-row-{i}")).w_full().shrink().items_center();
        if let Some(&ci) = by_line.get(&i) {
            let c = &changes[ci];
            // [widget] per-change controls: accept left / accept right / ignore
            // (mergeGutters.ts:61-115) — one marker at the change's first line.
            let mk = |tag: &str, glyph: &'static rune::Icon, color: rune::Color, act: &'static str| {
                let k2 = key.to_string();
                row()
                    .key(format!("merge-change-{ci}-{tag}"))
                    .role("button")
                    .label(act.to_string())
                    .help(act.to_string())
                    .w(14.0)
                    .h(14.0)
                    .shrink()
                    .center()
                    .child(icon(glyph, 14.0).color(color))
                    .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                        a.conflict_panel.focus_editor = k2.clone();
                        a.conflict_panel.focus_change = ci;
                        crate::app::dispatch(a, act, tx);
                    })
            };
            let dim = rune::Color::TRANSPARENT;
            let _ = dim;
            row_el = row_el
                .child(mk("yours", &icons::ARROW_LEFT, t.vcs_added, "merge.acceptYoursOne"))
                .child(mk("auto", &icons::CHECK, t.accent, "merge.resolveOne"))
                .child(mk("theirs", &icons::ARROW_RIGHT, t.vcs_modified, "merge.acceptTheirsOne"))
                .child(mk("ignore", &icons::CLOSE, t.fg_faint, "merge.ignoreOne"));
            if !c.is_resolved() && c.is_conflict() {
                // conflict line tint (mergeGutters.ts:213 color-mix 14% --vcs-conflict);
                // a resolved change paints NO background at all (same lines :213-231).
                row_el = row_el.fill(t.vcs_conflict.alpha(0.14));
            }
            if ci == active {
                // the current change's 3px stripe marker (resultStripe) — left border hint.
                row_el = row_el.border_sides([0.0, 0.0, 0.0, 3.0], t.accent);
            }
        }
        col_el = col_el.child(
            row_el.child(
                text(line.to_string())
                    .key(format!("merge-result-text-{i}"))
                    .font(k.ty.mono)
                    .color(t.fg_strong)
                    .label(line.to_string())
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            ),
        );
    }
    col_el
}

// The Compare drop-down (MergeEditor.tsx:504-515, mergeMenus.ts): six fixed pairs.
fn compare_menu(s: &App, k: &Kit, layer: &mut Vec<El>, state: &MenuState) {
    if !state.is_open() {
        return;
    }
    let Some(key) = active_merge_key(s) else { return };
    let items: [(&str, &str); 6] = [
        ("Yours and Result", "yoursResult"),
        ("Result and Theirs", "resultTheirs"),
        ("Yours and Theirs", "yoursTheirs"),
        ("Base and Yours", "baseYours"),
        ("Base and Result", "baseResult"),
        ("Base and Theirs", "baseTheirs"),
    ];
    // hf20 #5 tail: the .item() loop transcribed in order into the shared armed lane.
    let cmp_entries: Vec<crate::menu::ArmEntry> = items
        .iter()
        .map(|(label, target)| {
            let t = *target;
            let kk = key.clone();
            crate::menu::ArmEntry::Row(
                MenuItem::new(*label)
                    .key(format!("merge-cmp-{t}"))
                    .on_select(move |a: &mut App| merge_compare(a, &kk, t)),
            )
        })
        .collect();
    let menu = crate::menu::arm_menu_keyed(
        s,
        "merge-compare-menu",
        Menu::new("merge-compare-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Compare Contents")
            .at(160.0, 60.0)
            .min_width(220.0),
        cmp_entries,
    );
    let _ = state;
    menu.build_overlay(k, layer);
}

/// The Settings drop-down (:537-557): the autoApply toggle (D-22 persisted in the shell
/// config dir instead of localStorage).
fn settings_menu(s: &App, k: &Kit, layer: &mut Vec<El>, state: &MenuState) {
    if !state.is_open() {
        return;
    }
    let on = merge_auto_apply(s);
    // hf20 #5 tail: the .item() chain transcribed in order into the shared armed lane.
    let menu = crate::menu::arm_menu_keyed(
        s,
        "merge-settings-menu",
        Menu::new("merge-settings-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Settings")
            .at(160.0, 60.0)
            .min_width(320.0),
        vec![crate::menu::ArmEntry::Row(MenuItem::new("Automatically Apply Non-Conflicting Changes")
            .key("merge-auto-apply")
            .checked(on)
            .on_select(|a: &mut App| {
                let now = !merge_auto_apply(a);
                set_merge_auto_apply(a, now);
            }))],
    );
    let _ = state;
    menu.build_overlay(k, layer);
}

// ---------------------------------------------------------------------------
// Footer / gutter flows

fn footer_accept(s: &mut App, key: &str, side: Side) {
    let Some(ed) = s.conflict_editors.get(key) else { return };
    if ed.modified() {
        s.conflict_panel.confirm = Some(Confirm { kind: ConfirmKind::DiscardAccept(side), path: path_of_key(key) });
        s.conflict_panel.rev += 1;
        return;
    }
    accept_whole(s, key, side);
}

/// Accept Yours/Theirs take the side AS IT IS (MergeEditor.tsx:320: deleted side ⇒ null
/// ⇒ delete the file).
fn accept_whole(s: &mut App, key: &str, side: Side) {
    let Some(ed) = s.conflict_editors.get(key) else { return };
    let deleted = if side == LEFT { ed.deleted_left } else { ed.deleted_right };
    let text = if side == LEFT { ed.ours.clone() } else { ed.theirs.clone() };
    let path = ed.path.clone();
    let base = ch::base_name(&path).to_string();
    let title = notify::resolve_file(&base);
    let success = notify::resolved_staged(&base);
    run_write(s, &path, text, &title, &success, key, deleted);
}

/// Apply: the confirm gate, then the result (EOL rejoined like the reference's
/// doc.sliceString separator) → writeResolved (MergeEditor.tsx:281-299).
pub fn merge_apply(s: &mut App, key: &str) {
    let Some(ed) = s.conflict_editors.get(key) else { return };
    let remaining = ed.unresolved_count();
    if remaining > 0 {
        s.conflict_panel.confirm = Some(Confirm { kind: ConfirmKind::ApplyUnresolved, path: ed.path.clone() });
        s.conflict_panel.rev += 1;
        return;
    }
    let result = ed.result.clone();
    let path = ed.path.clone();
    let base = ch::base_name(&path).to_string();
    let title = notify::resolve_file(&base);
    let success = notify::resolved_staged(&base);
    run_write(s, &path, result, &title, &success, key, false);
}

/// `writeResolved` (MergeEditor.tsx:262-279): runOp `Resolve ${base}` -> write EXACTLY
/// (writeFileText {save,exact}) or DELETE when that side was the deleted one -> stage ->
/// `${base}: conflicts resolved`; then resolved=true + close the tab (:271-277); the
/// job's finally refreshNow runs at the adopt (conflict_poll).
fn run_write(s: &mut App, path: &str, text: String, title: &str, success: &str, key: &str, delete: bool) {
    let p = path.to_string();
    let key = key.to_string();
    let dir = s.engine.config_dir().to_path_buf();
    let root_abs = s.root_path.replace('/', std::path::MAIN_SEPARATOR_STR);
    let inbox = s.conflict_panel.accept_inbox.clone();
    let console = s.console_log.clone();
    let pending = s.git_pending.clone();
    let t2 = title.to_string();
    let sc = success.to_string();
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    crate::stash::log_console(&console, crate::stash::Kind::Cmd, title);
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result: Result<(), String> = (|| {
            engine.open_project(Path::new(&root_abs))?;
            let pp = Path::new(&p);
            if delete {
                engine.fs_delete(pp)?;
            } else {
                engine.write_file_text(pp, &text)?;
            }
            engine.vcs_stage(&[std::path::PathBuf::from(&p)])?;
            crate::stash::log_console(&console, crate::stash::Kind::Info, &sc);
            Ok(())
        })();
        if let Err(e) = &result {
            crate::stash::log_console(&console, crate::stash::Kind::Err, e);
        }
        if let Ok(mut g) = inbox.lock() {
            *g = Some((t2, sc, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
    if let Some(ed) = s.conflict_editors.get_mut(&key) {
        ed.resolved = true;
    }
    close_merge_tab(s, &key);
    s.conflict_panel.rev += 1;
}
// ---------------------------------------------------------------------------
// Confirms on top of the merge editor (confirmDialog: messages.tsx 460, danger icon,
// Windows ok-first order)

fn confirm_card(s: &App, k: &Kit) -> Option<El> {
    let c = s.conflict_panel.confirm.as_ref()?;
    let t = theme::tokens();
    let (title, message, ok_label, danger) = match c.kind {
        ConfirmKind::ApplyUnresolved => {
            let remaining = s.conflict_editors.get(&merge_key(&c.path)).map(|e| e.unresolved_count()).unwrap_or(1);
            (
                notify::UNRESOLVED_CHANGES_TITLE,
                notify::unresolved_apply_message(remaining),
                notify::MARK_RESOLVED,
                false,
            )
        }
        ConfirmKind::DiscardAccept(side) => (
            if side == LEFT { notify::ACCEPT_YOURS_TITLE } else { notify::ACCEPT_THEIRS_TITLE },
            notify::RESULT_CHANGED_DISCARD.to_string(),
            notify::DISCARD_CHANGES,
            true,
        ),
        ConfirmKind::CancelMerge => {
            (notify::CANCEL_MERGE_TITLE, notify::CANCEL_MERGE_MESSAGE.to_string(), notify::EXIT, true)
        }
    };
    let side = match c.kind {
        ConfirmKind::DiscardAccept(x) => x,
        _ => LEFT,
    };
    let apply_unresolved = matches!(c.kind, ConfirmKind::ApplyUnresolved);
    let path = c.path.clone();
    Some(
        col()
            .key("merge-confirm-dialog")
            .role("alertdialog")
            .label(title.to_string())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .on_press(confirm_cancel)
            .child(
                col()
                    .key("merge-confirm-card")
                    .w(460.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: centered confirm dialog → --radius-dialog 10.
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
                    .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                    .child(
                        row().gap(8.0).items_center().child(icon(&icons::WARNING, 16.0).color(t.warning)).child(
                            text(title.to_string())
                                .key("merge-confirm-title")
                                .font(k.ty.ui_medium)
                                .color(t.fg_strong)
                                .label(title.to_string()),
                        ),
                    )
                    .child(
                        text(message.clone())
                            .key("merge-confirm-message")
                            .font(k.ty.ui)
                            .color(t.fg_secondary)
                            .label(message),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                theme::dialog_button(ok_label.to_string())
                                    .variant(if danger { ButtonVariant::Danger } else { ButtonVariant::Submit })
                                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                                        confirm_ok(a, &path, apply_unresolved, side)
                                    })
                                    .build(k)
                                    .key("merge-confirm-ok"),
                            )
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(confirm_cancel)
                                    .build(k)
                                    .key("merge-confirm-cancel"),
                            ),
                    ),
            ),
    )
}

fn confirm_ok(s: &mut App, path: &str, apply_unresolved: bool, side: Side) {
    s.conflict_panel.confirm = None;
    s.conflict_panel.rev += 1;
    let key = merge_key(path);
    let Some(ed) = s.conflict_editors.get(&key) else { return };
    let base = ch::base_name(&ed.path).to_string();
    let title = notify::resolve_file(&base);
    let success = notify::resolved_staged(&base);
    let p = ed.path.clone();
    if apply_unresolved {
        run_write(s, &p, ed.result.clone(), &title, &success, &key, false);
    } else {
        // Discard Changes: take the side version AS IT IS (MergeEditor.tsx:320).
        let deleted = if side == LEFT { ed.deleted_left } else { ed.deleted_right };
        let text = if side == LEFT { ed.ours.clone() } else { ed.theirs.clone() };
        run_write(s, &p, text, &title, &success, &key, deleted);
    }
}
fn confirm_cancel(s: &mut App) {
    s.conflict_panel.confirm = None;
    s.conflict_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// Actions + dispatch

/// The merge.* ids (mergeActions.ts COMMANDS, the subset this slice runs) + the named
/// operation-control ids (actions.tsx / historyActions.tsx rows) + vcs.resolveConflicts.
pub const ACTIONS: &[&str] = &[
    "vcs.resolveConflicts",
    "vcs.merge.abort",
    "vcs.rebase.abort",
    "vcs.rebase.continue",
    "vcs.rebase.skip",
    "vcs.cherryPick.abort",
    "vcs.cherryPick.continue",
    "vcs.revert.abort",
    "vcs.revert.continue",
    "vcs.am.abort",
    "vcs.am.continue",
    "merge.applyLeft",
    "merge.applyAll",
    "merge.applyRight",
    "merge.resolveSimple",
    "merge.revert",
    "merge.acceptYours",
    "merge.acceptTheirs",
    "merge.apply",
    "merge.cancel",
    "merge.reload",
    "merge.compare",
    "merge.settings",
    "merge.prevDifference",
    "merge.nextDifference",
    "merge.acceptYoursOne",
    "merge.acceptTheirsOne",
    "merge.resolveOne",
    "merge.ignoreOne",
];

pub fn is_conflict_action(id: &str) -> bool {
    ACTIONS.contains(&id)
}

pub fn conflict_dispatch(s: &mut App, id: &str, _tx: &mut dyn UiOps) -> bool {
    if !is_conflict_action(id) {
        return false;
    }
    // Named control ids (the native Git menu rows): controlOperation(control, expected).
    match id {
        "vcs.resolveConflicts" => {
            show_conflicts_dialog(s);
            return true;
        }
        "vcs.merge.abort" => return control_dispatch(s, "abort", Some("merge")),
        "vcs.rebase.abort" => return control_dispatch(s, "abort", Some("rebase")),
        "vcs.rebase.continue" => return control_dispatch(s, "continue", Some("rebase")),
        "vcs.rebase.skip" => return control_dispatch(s, "skip", Some("rebase")),
        "vcs.cherryPick.abort" => return control_dispatch(s, "abort", Some("cherry-pick")),
        "vcs.cherryPick.continue" => return control_dispatch(s, "continue", Some("cherry-pick")),
        "vcs.revert.abort" => return control_dispatch(s, "abort", Some("revert")),
        "vcs.revert.continue" => return control_dispatch(s, "continue", Some("revert")),
        "vcs.am.abort" => return control_dispatch(s, "abort", Some("am")),
        "vcs.am.continue" => return control_dispatch(s, "continue", Some("am")),
        _ => {}
    }
    let focused = s.conflict_panel.focus_editor.clone();
    let key = if focused.is_empty() { active_merge_key(s).unwrap_or_default() } else { focused };
    if key.is_empty() {
        // No merge editor focus ⇒ the reference's when-clause disables every merge.* row:
        // silent no-op (context-gated actions, mergeActions.ts:69).
        return true;
    };
    match id {
        "merge.applyLeft" => run_model(s, &key, ModelAction::ApplyNon(Some(LEFT))),
        "merge.applyAll" => run_model(s, &key, ModelAction::ApplyNon(None)),
        "merge.applyRight" => run_model(s, &key, ModelAction::ApplyNon(Some(RIGHT))),
        "merge.resolveSimple" => run_model(s, &key, ModelAction::Simple),
        "merge.revert" => run_model(s, &key, ModelAction::Revert),
        "merge.acceptYours" => {
            let side = if s.conflict_editors.get(&key).is_some_and(|e| e.modified()) {
                s.conflict_panel.confirm =
                    Some(Confirm { kind: ConfirmKind::DiscardAccept(LEFT), path: path_of_key(&key) });
                s.conflict_panel.rev += 1;
                return true;
            } else {
                LEFT
            };
            accept_whole(s, &key, side);
        }
        "merge.acceptTheirs" => {
            if s.conflict_editors.get(&key).is_some_and(|e| e.modified()) {
                s.conflict_panel.confirm =
                    Some(Confirm { kind: ConfirmKind::DiscardAccept(RIGHT), path: path_of_key(&key) });
                s.conflict_panel.rev += 1;
                return true;
            }
            accept_whole(s, &key, RIGHT);
        }
        "merge.apply" => merge_apply(s, &key),
        "merge.cancel" => merge_cancel(s, &key),
        "merge.reload" => {
            let p = path_of_key(&key);
            open_merge_editor(s, &p);
        }
        "merge.compare" => {} // menu button (overlay), handled at press
        "merge.settings" => {}
        "merge.prevDifference" => step_change(s, &key, -1),
        "merge.nextDifference" => step_change(s, &key, 1),
        "merge.acceptYoursOne" => run_model(
            s,
            &key,
            ModelAction::One { index: s.conflict_panel.focus_change, action: OneAction::Accept(LEFT) },
        ),
        "merge.acceptTheirsOne" => run_model(
            s,
            &key,
            ModelAction::One { index: s.conflict_panel.focus_change, action: OneAction::Accept(RIGHT) },
        ),
        "merge.resolveOne" => {
            run_model(s, &key, ModelAction::One { index: s.conflict_panel.focus_change, action: OneAction::Auto })
        }
        "merge.ignoreOne" => run_model(
            s,
            &key,
            ModelAction::One { index: s.conflict_panel.focus_change, action: OneAction::Ignore(None) },
        ),
        _ => return false,
    }
    true
}

fn control_dispatch(s: &mut App, control: &'static str, expected: Option<&'static str>) -> bool {
    control_operation(s, control, expected);
    true
}

/// Previous/Next Change (MergeEditor.tsx:239-252): the first UNRESOLVED change after /
/// before the current position, wrapping to the first / last open one.
pub fn step_change(s: &mut App, key: &str, dir: i32) {
    let Some(ed) = s.conflict_editors.get_mut(key) else { return };
    let open: Vec<usize> = ed.changes.iter().enumerate().filter(|(_, c)| !c.is_resolved()).map(|(i, _)| i).collect();
    if open.is_empty() {
        return;
    }
    let cur = ed.active;
    // (:243-247) forward: the first open change after the current index else wrap to the
    // first; backward: the last open change before it else the LAST open one.
    let target = if dir > 0 {
        open.iter().copied().find(|i| *i > cur).or_else(|| open.first().copied())
    } else {
        open.iter().rev().copied().find(|i| *i < cur).or_else(|| open.last().copied())
    };
    if let Some(t) = target {
        ed.active = t;
        s.conflict_panel.rev += 1;
    }
}

/// Mounts the G14 overlays (the Conflicts dialog + merge confirms).
pub fn overlay(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if let Some(el) = conflicts_dialog(s, k) {
        layer.push(el);
    }
    if let Some(el) = confirm_card(s, k) {
        layer.push(el);
    }
}

// ---------------------------------------------------------------------------
// W10 G14 tests

#[cfg(test)]
mod tests_w10_conflict {
    use super::*;

    /// D-24 (hotfix-6): the Escape chain inside the G14 surfaces. The reference's Dialog
    /// closes on Escape; the merge confirm sits ON TOP of whatever opened it, so a single
    /// Escape must close the confirm ONLY and the next one the dialog — the same
    /// topmost-only ordering as dialogs' w13_store_escape_closes_topmost_only. The card
    /// owns no text input, so there is no "clear the query first" stage.
    #[test]
    fn h6_escape_closes_confirm_before_the_dialog() {
        let mut a = App::new(std::env::temp_dir().join(format!("gitrune-h6-esc-{}", std::process::id())));
        a.commit_panel.status = vec![ide_vcs::FileStatus {
            path: ide_core::IpcPath(std::path::PathBuf::from("src/conflict.rs")),
            rel_path: "src/conflict.rs".into(),
            staged: None,
            unstaged: Some(ide_vcs::ChangeKind::Conflicted),
            renamed_from: None,
        }];
        show_conflicts_dialog(&mut a);
        assert!(a.conflict_panel.dialog, "the dialog opens over conflicts");
        // A queued merge-editor confirm is the topmost card.
        a.conflict_panel.confirm = Some(Confirm { kind: ConfirmKind::CancelMerge, path: "src/conflict.rs".into() });
        assert!(escape(&mut a), "Escape is consumed");
        assert!(a.conflict_panel.confirm.is_none(), "the topmost closed");
        assert!(a.conflict_panel.dialog, "the conflicts card survives");
        assert!(escape(&mut a));
        assert!(!a.conflict_panel.dialog, "the second Escape closes the dialog itself");
        assert!(!escape(&mut a), "nothing left to close: the key keeps flowing");
        // Re-open works after the Escape close (the ledger's "later reopen fine").
        show_conflicts_dialog(&mut a);
        assert!(a.conflict_panel.dialog);
        // The close clears the armed continue lane exactly like the Close button / scrim
        // (dialog_dismiss parity).
        a.conflict_panel.continue_when_resolved = Some("rebase");
        assert!(escape(&mut a));
        assert!(a.conflict_panel.continue_when_resolved.is_none(), "dismiss parity");
    }
}

#[cfg(test)]
mod tests_w10_conflict_legacy {
    use super::*;

    const SAMPLE: &str =
        "keep\n<<<<<<< HEAD\nours1\nours2\n||||||| base\nshared\n=======\ntheirs1\n>>>>>>> feature\nkeep\n";

    #[test]
    fn w14_parse_conflicts_diff3() {
        let b = parse_conflicts(SAMPLE);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].ours, "ours1\nours2\n");
        assert_eq!(b[0].base.as_deref(), Some("shared\n"));
        assert_eq!(b[0].theirs, "theirs1\n");
        assert_eq!(b[0].ours_label, "HEAD");
        assert_eq!(b[0].theirs_label, "feature");
        // from/to cover the whole block incl. markers + terminators.
        let chars: Vec<char> = SAMPLE.chars().collect();
        assert_eq!(
            &chars[b[0].from..b[0].to].iter().collect::<String>(),
            &SAMPLE[SAMPLE.find("<<<<<<<").unwrap()..SAMPLE.find(">>>>>>> ").unwrap() + ">>>>>>> feature\n".len()]
        );
    }

    #[test]
    fn w14_parse_conflicts_edges() {
        // No diff3 section:
        let b = parse_conflicts("<<<<<<< A\nx\n=======\ny\n>>>>>>> B\n");
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].base, None);
        assert_eq!(b[0].ours, "x\n");
        // Malformed: no END marker ⇒ no block (:59).
        assert!(parse_conflicts("<<<<<<< A\nx\n=======\ny\n").is_empty());
        // Nested START resets the scan: the inner block parses, the outer doesn't.
        let b = parse_conflicts("<<<<<<< A\nx\n<<<<<<< B\ny\n=======\nz\n>>>>>>> B\n");
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].ours, "y\n");
        // Marker boundary: `<<<<<<<x` (char 7 not space/EOL) is NOT a marker.
        assert!(parse_conflicts("<<<<<<<x\na\n=======\nb\n>>>>>>>y\n").is_empty());
        // `<<<<<<< HEAD` with trailing text IS one (space), CRLF too.
        let b = parse_conflicts("<<<<<<< HEAD\r\nx\r\n=======\r\ny\r\n>>>>>>> B\r\n");
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].ours, "x\r\n");
    }

    #[test]
    fn w14_resolution_text_and_all() {
        let b = &parse_conflicts(SAMPLE)[0];
        assert_eq!(resolution_text(b, Resolution::Ours, false), "ours1\nours2\n");
        // reversed (rebase): the user's side is the `>>>>>>>` section.
        assert_eq!(resolution_text(b, Resolution::Ours, true), "theirs1\n");
        assert_eq!(resolution_text(b, Resolution::Theirs, false), "theirs1\n");
        assert_eq!(resolution_text(b, Resolution::Base, false), "shared\n");
        assert_eq!(resolution_text(b, Resolution::Both, false), "ours1\nours2\ntheirs1\n");
        // both keeps a newline fix when `ours` lacks the terminator:
        let nb = Block {
            from: 0,
            to: 0,
            ours: "a".into(),
            base: None,
            theirs: "b\n".into(),
            ours_label: "".into(),
            theirs_label: "".into(),
        };
        assert_eq!(resolution_text(&nb, Resolution::Both, false), "a\nb\n");
        let r = resolve_all(SAMPLE, Resolution::Ours, false);
        assert_eq!(r, "keep\nours1\nours2\nkeep\n");
        assert!(parse_conflicts(&r).is_empty());
    }

    #[test]
    fn w14_block_at_semantics() {
        let b = parse_conflicts(SAMPLE);
        assert_eq!(block_at(&b, b[0].from), Some(0));
        assert_eq!(block_at(&b, b[0].to - 1), Some(0));
        assert_eq!(block_at(&b, b[0].to), None);
    }

    #[test]
    fn w14_classify_matrix() {
        assert_eq!(classify("x", "x", "x"), None);
        assert_eq!(classify("y", "x", "x"), Some(Kind::Left));
        assert_eq!(classify("x", "x", "z"), Some(Kind::Right));
        assert_eq!(classify("y", "x", "y"), Some(Kind::Both));
        assert_eq!(classify("y", "x", "z"), Some(Kind::Conflict));
        // base empty (both add): same ⇒ both, differ ⇒ conflict; one-sided adds.
        assert_eq!(classify("n", "", "n"), Some(Kind::Both));
        assert_eq!(classify("a", "", "b"), Some(Kind::Conflict));
        assert_eq!(classify("", "", "b"), Some(Kind::Right));
        assert_eq!(classify("a", "", ""), Some(Kind::Left));
        // both delete.
        assert_eq!(classify("", "x", ""), Some(Kind::Both));
    }

    #[test]
    fn w14_merge_titles_per_operation() {
        let sides = |op: Option<&str>, branch: Option<&str>, commit: Option<&str>, other: Option<&str>| MergeSides {
            operation: op.map(str::to_string),
            reversed: false,
            branch: branch.map(str::to_string),
            commit: commit.map(str::to_string),
            other_branch: other.map(str::to_string),
        };
        assert_eq!(
            merge_titles(Some(&sides(Some("rebase"), Some("main"), Some("ab12cd"), Some("topic")))),
            ("Rebasing ab12cd from main".to_string(), "Already rebased commits and commits from topic".to_string())
        );
        assert_eq!(
            merge_titles(Some(&sides(Some("merge"), Some("main"), None, Some("feat")))),
            ("Changes from main".to_string(), "Changes from feat".to_string())
        );
        assert_eq!(
            merge_titles(Some(&sides(Some("merge"), None, Some("dead123"), None))),
            ("Your version".to_string(), "Changes from dead123".to_string())
        );
        assert_eq!(
            merge_titles(Some(&sides(Some("unstash"), Some("main"), None, None))),
            ("Your uncommitted changes".to_string(), "Changes from main".to_string())
        );
        assert_eq!(
            merge_titles(Some(&sides(Some("cherry-pick"), None, Some("beef1"), None))),
            ("Local Changes".to_string(), "Changes from cherry-pick beef1".to_string())
        );
        assert_eq!(
            merge_titles(Some(&sides(None, Some("x"), None, None))),
            ("Your version, branch x".to_string(), "Theirs (incoming)".to_string())
        );
        assert_eq!(merge_titles(None), ("Your version".to_string(), "Theirs (incoming)".to_string()));
    }

    #[test]
    fn w14_banner_state_machine() {
        // op × conflicts matrix (operations.tsx:214-247).
        let b = banner(Some("merge"), Some("feat"), 0, false).unwrap();
        assert_eq!(b.aria, "Merge in progress");
        assert_eq!(b.title, "Merging feat");
        assert_eq!(b.suffix, " · commit to conclude");
        assert_eq!(
            b.links.iter().map(|l| (l.label.as_str(), l.id)).collect::<Vec<_>>(),
            vec![("Abort", "vcs.merge.abort")]
        );
        let b = banner(Some("rebase"), None, 2, false).unwrap();
        assert_eq!(b.title, "Rebasing");
        assert_eq!(b.suffix, " · 2 conflicts");
        assert_eq!(
            b.links.iter().map(|l| l.label.as_str()).collect::<Vec<_>>(),
            vec!["Resolve\u{2026}", "Continue", "Skip", "Abort"]
        );
        assert!(b.links[1].disabled, "continue disabled while conflicts > 0");
        assert!(!b.links[3].disabled);
        let b = banner(Some("cherry-pick"), None, 0, true).unwrap();
        assert_eq!(b.links.iter().map(|l| l.label.as_str()).collect::<Vec<_>>(), vec!["Continue", "Abort"]);
        assert!(b.links.iter().all(|l| l.disabled), "busy disables all");
        // Conflicts WITHOUT an operation (stash apply): the standalone banner.
        let b = banner(None, None, 1, false).unwrap();
        assert_eq!(b.aria, "Merge conflicts");
        assert_eq!(b.title, "Unresolved merge conflicts");
        assert_eq!(b.links.iter().map(|l| l.id).collect::<Vec<_>>(), vec!["vcs.resolveConflicts"]);
        // Neither ⇒ no banner at all (:220).
        assert!(banner(None, None, 0, false).is_none());
        assert!(banner(Some("nonsense"), None, 0, false).is_none());
    }

    #[test]
    fn w14_widget_and_labels() {
        // controlLabel nouns (operations.tsx:81-84) feed the widget tooltips.
        assert_eq!(notify::control_label("rebase", "continue"), "Continue Rebase");
        assert_eq!(notify::control_label("cherry-pick", "abort"), "Abort Cherry-Pick");
        assert_eq!(notify::control_label("am", "abort"), "Abort Patch Application");
        assert_eq!(notify::control_label("rebase", "skip"), "Skip Commit");
        assert_eq!(banner_control_id("cherry-pick", "continue"), "vcs.cherryPick.continue");
        assert_eq!(banner_control_id("merge", "abort"), "vcs.merge.abort");
    }

    #[test]
    fn w14_start_merge_simple_onesided() {
        let left = "a\nB-x\nc\n";
        let base = "a\nb\nc\n";
        let right = "a\nb\nc\nd\n";
        let (result, changes) = start_merge(left, base, right);
        assert_eq!(result, base, "the result starts as the base");
        assert_eq!(changes.len(), 2, "one left change + one right change");
        assert_eq!(changes.iter().filter(|c| c.kind == Kind::Left).count(), 1);
        assert_eq!(changes.iter().filter(|c| c.kind == Kind::Right).count(), 1);
        assert!(changes.iter().all(|c| !c.is_resolved()));
    }

    #[test]
    fn w14_accept_oneside_then_second() {
        // A one-line conflict between aligned context (markers on BOTH sides would
        // align their shared lines and split the block; context keeps one change).
        let left = "x\nours\ny\n";
        let base = "x\nbase\ny\n";
        let right = "x\ntheirs\ny\n";
        let (mut result, mut changes) = start_merge(left, base, right);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, Kind::Conflict);
        // accept LEFT, non-resolve: oneside (mergeModel.ts:170-176) - theirs still open.
        let p = plan_accept(&result, &changes[0], 0, LEFT, false).unwrap();
        apply_plans(&mut result, &mut changes, &[p]);
        assert_eq!(result, "x\nours\ny\n");
        assert!(changes[0].oneside);
        assert!(!changes[0].is_resolved());
        // the second side APPENDS on a line of its own (:178-185).
        let p = plan_accept(&result, &changes[0], 0, RIGHT, false).unwrap();
        apply_plans(&mut result, &mut changes, &[p]);
        assert_eq!(result, "x\nours\ntheirs\ny\n");
        assert!(changes[0].is_resolved());
    }

    #[test]
    fn w14_nonconflict_accept_settles_immediately() {
        let (mut result, mut changes) = start_merge("a\nL\n", "a\nb\n", "a\nb\n");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, Kind::Left);
        let p = plan_accept(&result, &changes[0], 0, LEFT, false).unwrap();
        apply_plans(&mut result, &mut changes, &[p]);
        assert_eq!(result, "a\nL\n");
        assert!(changes[0].is_resolved(), "a non-conflict settles on one accept (:169)");
    }

    #[test]
    fn w14_auto_resolve_word_level() {
        // Conflict whose sides touched different WORDS ⇒ auto (tryResolve).
        let base = "one two three\n";
        let left = "ONE two three\n";
        let right = "one two THREE\n";
        let (result, changes) = start_merge(left, base, right);
        assert_eq!(changes.len(), 1);
        let c = &changes[0];
        assert_eq!(c.kind, Kind::Conflict);
        assert_eq!(c.auto.as_deref(), Some("ONE two THREE\n"), "the word-level merge");
        // Resolve Simple (auto over all) applies it without a decision.
        let mut result = result;
        let mut changes = changes;
        assert!(resolve_simple(&mut result, &mut changes));
        assert_eq!(result, "ONE two THREE\n");
        assert!(changes[0].is_resolved());
    }

    #[test]
    fn w14_apply_all_and_revert() {
        // ADJACENT edits cluster together (diff3.ts:41 "overlap or touch") - so the two
        // side changes need a context line between them to stay separate.
        let (mut result, mut changes) = start_merge("a\nL\nc\nd\ne\n", "a\nb\nc\nd\ne\n", "a\nb\nc\nD\ne\n");
        assert_eq!(changes.len(), 2, "two one-sided changes");
        let sm = summarize(&result, &changes);
        assert!(sm.left && sm.right && sm.all, "both sides have non-conflicting changes");
        assert!(sm.simple, "canResolveAutomatically(base) is true for any open change");
        assert!(!sm.revert);
        assert_eq!(sm.pending, 2);
        assert_eq!(sm.conflicts, 0);
        // Apply all non-conflicting: both settle.
        assert!(apply_non_conflicting(&mut result, &mut changes, None));
        assert_eq!(result, "a\nL\nc\nD\ne\n");
        assert!(summarize(&result, &changes).revert);
        // Revert Conflict Resolution: settled changes go back to the base.
        assert!(revert_resolved(&mut result, &mut changes));
        assert_eq!(result, "a\nb\nc\nd\ne\n", "settled changes go back to the BASE");
        assert!(changes.iter().all(|c| !c.is_resolved()));
    }

    #[test]
    fn w14_accept_all_settles_every_change() {
        // mergeModel applyTo(ALL, {accept, resolve:true}): every change settles with its
        // side's text (the oneside append never appears because resolve settles).
        let (mut result, mut changes) = start_merge("x\nours\ny\n", "x\nbase\ny\n", "x\ntheirs\ny\n");
        assert_eq!(changes[0].kind, Kind::Conflict);
        assert!(accept_all(&mut result, &mut changes, LEFT));
        assert_eq!(result, "x\nours\ny\n");
        assert!(changes.iter().all(|c| c.is_resolved()));
    }

    #[test]
    fn w14_ignore_keeps_current_text() {
        let (mut result, mut changes) = start_merge("a\nL\nc\n", "a\nb\nc\n", "a\nb\nc\n");
        let p = plan_ignore(&changes[0], 0, None);
        assert!(apply_plans(&mut result, &mut changes, &[p]));
        assert_eq!(result, "a\nb\nc\n", "ignored: the result keeps what it has");
        assert!(changes[0].is_resolved());
    }

    #[test]
    fn w14_summary_counts_drive_toolbar() {
        let (result, changes) = start_merge("x\n1\n", "x\n0\n", "y\n0\n");
        let sm = summarize(&result, &changes);
        assert_eq!(sm.pending, changes.iter().filter(|c| !c.is_resolved()).count());
        assert_eq!(sm.conflicts, changes.iter().filter(|c| !c.is_resolved() && c.kind == Kind::Conflict).count());
        // The status text exact forms:
        assert_eq!(notify::merge_status_text(2, 0), "2 changes left");
        assert_eq!(notify::merge_status_text(1, 1), "1 change left, 1 conflict");
        assert_eq!(notify::merge_status_text(0, 0), "All changes processed");
    }

    #[test]
    fn w14_conflicted_files_effective_kind() {
        let st =
            |p: &str, staged: Option<ide_vcs::ChangeKind>, unstaged: Option<ide_vcs::ChangeKind>| ide_vcs::FileStatus {
                path: std::path::PathBuf::from(p).into(),
                rel_path: p.rsplit('/').next().unwrap_or(p).to_string(),
                staged,
                unstaged,
                renamed_from: None,
            };
        let files = conflicted_files(&[
            st("E:/r/a.txt", None, Some(ide_vcs::ChangeKind::Conflicted)),
            st("E:/r/b.txt", Some(ide_vcs::ChangeKind::Modified), None),
        ]);
        assert_eq!(files, vec!["E:/r/a.txt".to_string()]);
    }

    #[test]
    fn w14_merge_key_roundtrip() {
        assert_eq!(merge_key("E:/r/a.txt"), "merge:E:/r/a.txt");
        assert_eq!(path_from_key("merge:E:/r/a.txt"), Some("E:/r/a.txt"));
        assert_eq!(path_from_key("diff:x"), None);
    }
}
