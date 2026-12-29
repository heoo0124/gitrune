//! W6 (G10): the pure diff-viewer model.
//!
//! Ported field-for-field from the Tauri reference's spec sources, with the decision recorded in
//! the slice brief and `docs/v5-log.md` (self-rendered hunks, not kit `DiffView`): the reference's
//! chunk computation is IDEA's own comparison monkey-patched into MergeView
//! (`src/features/vcs/diffOptions.ts:104-190`), so the *behaviour* lives here rather than in any
//! library:
//!
//! - chunks/“differences” = IDEA `compareTexts` line fragments (`comparison/index.ts`, the ported
//!   semantics: lines matched under the ignore policy, no merging of nearby changes);
//! - 4-value ignore policy `Do not ignore / Trim whitespaces / Ignore whitespaces / Ignore
//!   whitespaces and empty lines` (`diffOptions.ts:31-36`, line identity via
//!   `comparison/text.ts:111-114` `lineKey` + `stripSpaces`);
//! - collapsed unchanged fragments `{margin: 3, minSize: 6}` (`DiffEditor.tsx:413`), the widget
//!   text `N unchanged lines` (G10 item list + kit `diff/view/labels.rs:185-186` English parity);
//! - word-level highlight fragments for paired changed lines (`cm.ts:284-291`, `byWord.ts`
//!   semantics: change runs expanded over the whitespace between them);
//! - the counter text exactly as `DiffEditor.tsx:1137-1159` with the catalog ICU forms
//!   `{count} difference(s)` / `{current} of {count} differences` / ` · Whitespace-only changes`
//!   (`src/platform/locales/text/zh.json` keys prove the shape);
//! - difference navigation `step(dir)` in the RIGHT pane with no wrap, the two-press
//!   next-file hint past the boundary (`DiffEditor.tsx:650-709`), current = chunk under the
//!   caret (`updateChunkInfo`, DiffEditor.tsx:333-348);
//! - the diff inputs (`DiffSide`/`DiffData`), tab keys and the tab title format from
//!   `diffInput.ts:64-130` (`name (HEAD ↔ Your version)` — verified; the brief's “Diff of path”
//!   does not exist in the source);
//! - hunk staging mapping from `DiffEditor.tsx:776-803` + `hunks.ts:90-107` `hunksOverlapping`
//!   against `ide-vcs`'s `LineHunk` conventions (0-based lines).
//!
//! Everything here is `pure data + pure functions` (no rune imports) so the rules stay unit
//! testable; the view + wiring live in `app.rs` / the preview pane in `commit.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Options (diffOptions.ts:17-51)
// ---------------------------------------------------------------------------

/// `DiffMode` (diffOptions.ts:13): side-by-side vs one column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffMode {
    #[default]
    Split,
    Unified,
}

impl DiffMode {
    pub fn as_str(self) -> &'static str {
        match self {
            DiffMode::Split => "split",
            DiffMode::Unified => "unified",
        }
    }
}

/// `IgnorePolicy` (diffOptions.ts:14). The toolbar Select shows the four labels
/// `Do not ignore` / `Trim whitespaces` / `Ignore whitespaces` / `Ignore whitespaces and empty
/// lines` (diffOptions.ts:31-36).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IgnorePolicy {
    #[default]
    None,
    Trim,
    Whitespace,
    WhitespaceAndLines,
}

impl IgnorePolicy {
    /// `IGNORE_OPTIONS` order (diffOptions.ts:31-36) — menus iterate this.
    pub const ALL: [IgnorePolicy; 4] =
        [IgnorePolicy::None, IgnorePolicy::Trim, IgnorePolicy::Whitespace, IgnorePolicy::WhitespaceAndLines];

    pub fn as_str(self) -> &'static str {
        match self {
            IgnorePolicy::None => "none",
            IgnorePolicy::Trim => "trim",
            IgnorePolicy::Whitespace => "whitespace",
            IgnorePolicy::WhitespaceAndLines => "whitespaceAndLines",
        }
    }
    pub fn from_str(s: &str) -> Option<IgnorePolicy> {
        Some(match s {
            "none" => IgnorePolicy::None,
            "trim" => IgnorePolicy::Trim,
            "whitespace" => IgnorePolicy::Whitespace,
            "whitespaceAndLines" => IgnorePolicy::WhitespaceAndLines,
            _ => return None,
        })
    }
    /// The picker label, verbatim from `IGNORE_OPTIONS` (diffOptions.ts:31-36; en is identity,
    /// zh.json carries the translation).
    pub fn label(self) -> &'static str {
        match self {
            IgnorePolicy::None => "Do not ignore",
            IgnorePolicy::Trim => "Trim whitespaces",
            IgnorePolicy::Whitespace => "Ignore whitespaces",
            IgnorePolicy::WhitespaceAndLines => "Ignore whitespaces and empty lines",
        }
    }
    /// The reference maps trim/whitespace variants onto the comparison policy
    /// `default`/`trim`/`ignore` (diffOptions.ts:97-102); `whitespaceAndLines` adds `trimChunks`.
    fn key(self, line: &str) -> String {
        match self {
            IgnorePolicy::None => line.to_string(),
            IgnorePolicy::Trim => trim_spaces(line),
            IgnorePolicy::Whitespace | IgnorePolicy::WhitespaceAndLines => strip_spaces(line),
        }
    }
}

/// `HighlightPolicy` (diffOptions.ts:15, 38-42).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighlightPolicy {
    #[default]
    Words,
    Lines,
    None,
}

impl HighlightPolicy {
    /// `HIGHLIGHT_OPTIONS` order (diffOptions.ts:38-42).
    pub const ALL: [HighlightPolicy; 3] = [HighlightPolicy::Words, HighlightPolicy::Lines, HighlightPolicy::None];

    pub fn as_str(self) -> &'static str {
        match self {
            HighlightPolicy::Words => "words",
            HighlightPolicy::Lines => "lines",
            HighlightPolicy::None => "none",
        }
    }
    pub fn from_str(s: &str) -> Option<HighlightPolicy> {
        Some(match s {
            "words" => HighlightPolicy::Words,
            "lines" => HighlightPolicy::Lines,
            "none" => HighlightPolicy::None,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            HighlightPolicy::Words => "Highlight words",
            HighlightPolicy::Lines => "Highlight lines",
            HighlightPolicy::None => "Do not highlight",
        }
    }
}

/// `DiffViewOptions` (diffOptions.ts:17-29) + `DEFAULT_DIFF_OPTIONS` (diffOptions.ts:44-51):
/// `{mode:"split", ignore:"none", highlight:"words", collapse:true, syncScroll:true,
/// alignChanges:false}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffViewOptions {
    pub mode: DiffMode,
    pub ignore: IgnorePolicy,
    pub highlight: HighlightPolicy,
    pub collapse: bool,
    pub sync_scroll: bool,
    pub align_changes: bool,
}

impl Default for DiffViewOptions {
    fn default() -> Self {
        Self {
            mode: DiffMode::Split,
            ignore: IgnorePolicy::None,
            highlight: HighlightPolicy::Words,
            collapse: true,
            sync_scroll: true,
            align_changes: false,
        }
    }
}

impl DiffViewOptions {
    /// `parseDiffOptions` (diffOptions.ts:59-70): per-field fallback to the defaults.
    pub fn from_json(v: &serde_json::Value) -> Self {
        let d = Self::default();
        let s = |key: &str| v.get(key).and_then(|x| x.as_str());
        Self {
            mode: match s("mode") {
                Some("unified") => DiffMode::Unified,
                _ => DiffMode::Split,
            },
            ignore: s("ignore").and_then(IgnorePolicy::from_str).unwrap_or(d.ignore),
            highlight: s("highlight").and_then(HighlightPolicy::from_str).unwrap_or(d.highlight),
            collapse: v.get("collapse").and_then(|x| x.as_bool()).unwrap_or(d.collapse),
            sync_scroll: v.get("syncScroll").and_then(|x| x.as_bool()).unwrap_or(d.sync_scroll),
            align_changes: v.get("alignChanges").and_then(|x| x.as_bool()).unwrap_or(d.align_changes),
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "mode": self.mode.as_str(),
            "ignore": self.ignore.as_str(),
            "highlight": self.highlight.as_str(),
            "collapse": self.collapse,
            "syncScroll": self.sync_scroll,
            "alignChanges": self.align_changes,
        })
    }

    /// Persistence (diffOptions.ts:53 `openidea.vcs.diffOptions` in localStorage). The shell owns
    /// its data dir (lessons §4.13): the same blob lands in `<config dir>/diff-options.json`.
    pub fn load(dir: &Path) -> DiffViewOptions {
        let file = dir.join("diff-options.json");
        std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .map(|v| Self::from_json(&v))
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let _ = std::fs::create_dir_all(dir);
        std::fs::write(dir.join("diff-options.json"), self.to_json().to_string())
    }
}

/// Collapse geometry: `collapseUnchanged = {margin: 3, minSize: 6}` (DiffEditor.tsx:413).
pub const COLLAPSE_MARGIN: usize = 3;
pub const COLLAPSE_MIN_SIZE: usize = 6;

/// Lines one expander click reveals on each side (behaviour 76 “expanding in one pane expands the
/// mapped position”; the kit's `EXPAND_STEP`, rune-kit-core diff/state.rs:124, is 20 — the
/// reference pages by a viewport, the shell pages 20 and notes it).
pub const EXPAND_STEP: usize = 20;

/// The divider between the split panes (behaviour 81: a 30px divider carries the apply arrows).
/// `.cm-diffDivider { width: 30px; border-left/right: 1px }` (DiffEditor.module.css:233-241;
/// box-sizing:border-box, global.css:14). Hotfix-13 (AUDIT.md row 2): pre-fix this constant was
/// MODEL-ONLY — `split_layout` fed its own tests while the VIEW painted the panes flush, so the
/// rendered divider measured 0. The view's split rows now mount a `diff_divider_cell` of this
/// width between the halves (empty band + 1px side rules; the kit's apply-arrow lane stays
/// deferred, as the divider's svg overlay has no shell analogue yet).
pub const DIVIDER_W: f32 = 30.0;

// ---------------------------------------------------------------------------
// Whitespace helpers (comparison/text.ts:11,102-114)
// ---------------------------------------------------------------------------

/// `isSpace` (text.ts:11): `" " | "\t" | "\n"` (lines are broken already, so here space+tab).
fn is_ws(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\n'
}

/// `stripSpaces` (text.ts:102): the text without `[ \t\n]+`.
pub fn strip_spaces(s: &str) -> String {
    s.chars().filter(|c| !is_ws(*c)).collect()
}

/// `trimSpaces` (text.ts:105-109): without surrounding whitespace.
pub fn trim_spaces(s: &str) -> String {
    let t = s.trim_matches(|c: char| is_ws(c));
    t.to_string()
}

// ---------------------------------------------------------------------------
// Line model
// ---------------------------------------------------------------------------

/// What a line of a hunk is: `LineKind` of the reference viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

/// One line of a chunk (the viewer's row content). Byte ranges index `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// 1-based number on the old side (`None` for an added line).
    pub old: Option<u32>,
    /// 1-based number on the new side (`None` for a removed line).
    pub new: Option<u32>,
    pub text: String,
    /// Word-change byte ranges (IDEA's inner fragments) when this line pairs with one and
    /// `highlight == words`; empty otherwise.
    pub ranges: Vec<(usize, usize)>,
}

/// A chunk of adjacent changes — the unit the counter counts and `step(dir)` navigates
/// (`Chunk` in `@codemirror/merge`, built by `ideaChunks`, diffOptions.ts:140-174).
/// 0-based half-open line spans on each side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub from_a: usize,
    pub to_a: usize,
    pub from_b: usize,
    pub to_b: usize,
    /// Changed lines in display order (removed first, then added), with numbers and word ranges.
    pub lines: Vec<DiffLine>,
}

/// An unchanged run collapsed into one expander row (behaviour 76).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gap {
    /// Index into the gap list (also the hunk boundary: gap `g` sits after chunk `g-1`).
    pub index: usize,
    pub old_from: usize,
    pub old_to: usize,
    pub new_from: usize,
    pub new_to: usize,
    /// Extra lines already revealed at the top (one click adds [`EXPAND_STEP`] per side).
    pub revealed: usize,
}

impl Gap {
    pub fn len(&self) -> usize {
        self.old_to - self.old_from
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Lines hidden behind the widget given the mode (collapsed with the margin/minSize rule;
    /// an uncollapsed or too-short run shows every line and hides none).
    pub fn hidden_as(&self, collapsed: bool) -> usize {
        let run = self.len();
        if !collapsed || run < COLLAPSE_MIN_SIZE {
            return 0;
        }
        let shown = (2 * COLLAPSE_MARGIN + self.revealed).min(run);
        run - shown
    }
    /// Hidden under the current collapse setting (geometry is rebuilt on toggle; this reads the
    /// stored `revealed` progress).
    pub fn hidden(&self) -> usize {
        self.hidden_as(true)
    }
    /// The widget text: `N unchanged lines` / `1 unchanged line` (G10 collapsed-lines widget;
    /// matches kit `DiffLabel::UnchangedLines` English, labels.rs:185-186).
    pub fn label(&self) -> String {
        let n = self.hidden();
        if n == 1 {
            "1 unchanged line".to_string()
        } else {
            format!("{n} unchanged lines")
        }
    }
    /// The expand button name (kit labels.rs:191-192): `Show N more lines below` for the
    /// remaining hidden lines.
    pub fn expand_label(&self) -> String {
        let n = self.hidden();
        format!("Show {n} more lines below")
    }
}

/// A row of the unified view: one line, or the expander between chunks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Line(DiffLine),
    GapRow { gap: usize },
}

/// One side of a split row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Line(DiffLine),
    /// The padded side of an unpaired changed line (behaviour 81: unpadded panes, changes join
    /// with the divider).
    Blank,
}

/// A split-mode row (both panes at once; unaligned default — the panes scroll themselves,
/// behaviour/diffScroll.ts:184-320).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitRow {
    pub left: Cell,
    pub right: Cell,
    /// Set on an expander row (shared between the panes).
    pub gap: Option<usize>,
}

// ---------------------------------------------------------------------------
// Word diff (cm.ts:284-291 diffWords + byWord.ts semantics)
// ---------------------------------------------------------------------------

/// Token classes per `comparison/text.ts`: whitespace / "alpha" runs / punctuation. A run of
/// alpha characters breaks at ASCII punctuation and at every continuous-script character
/// (`getInlineChunks`, byWord.ts:39-66) — CJK ideographs are words on their own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tok {
    Space,
    Word,
    Punct,
}

/// `isPunctuation` (text.ts:16-19): ASCII punctuation, except `_`.
fn is_punct(c: char) -> bool {
    let t = c as u32;
    t != 95 && ((33..=47).contains(&t) || (58..=64).contains(&t) || (91..=96).contains(&t) || (123..=126).contains(&t))
}

/// `isContinuousScript` (text.ts:31-39): characters that are words on their own — CJK
/// ideographs, spaceless scripts (Hiragana/Katakana/Thai/Javanese), symbols, anything outside
/// the BMP; decimal digits stay with their run. The Unicode-set tests are approximated with
/// `char` methods + script-range tables (no unicode-properties dep in the shell, NOTE).
fn is_continuous_script(c: char) -> bool {
    let t = c as u32;
    if t < 128 {
        return false;
    }
    if c.is_numeric() {
        return false; // \p{Nd} first (text.ts:34)
    }
    if t > 0xffff {
        return true; // astral (text.ts:35)
    }
    // IDEOGRAPHIC (text.ts:26/36) BEFORE the alphabetic test: Han is \p{Alphabetic} yet still
    // splits per character in the reference.
    if matches!(c, '\u{3005}'..='\u{3007}' | '\u{3021}'..='\u{3029}' | '\u{3038}'..='\u{303b}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}') {
        return true;
    }
    if !c.is_alphabetic() {
        return true; // symbols (text.ts:37)
    }
    // Hiragana, Katakana, Thai, Javanese (SPACELESS_SCRIPT, text.ts:28/38).
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{0e00}'..='\u{0e7f}' | '\u{a980}'..='\u{a9df}')
}

/// The token spans (byte ranges) of `s`, IDEA's word boundaries (`getInlineChunks`,
/// byWord.ts:39-66): letters/digits (excluding ASCII punctuation and `_`) accumulate into
/// words, but every continuous-script character (CJK ideographs, symbols, astral) starts its
/// own one-character word; whitespace and punctuation are their own tokens.
fn tokenize(s: &str) -> Vec<(usize, usize, Tok)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let ch: char = s[i..].chars().next().expect("non-empty");
        let start = i;
        i += ch.len_utf8();
        if is_ws(ch) {
            out.push((start, i, Tok::Space));
        } else if is_punct(ch) {
            out.push((start, i, Tok::Punct));
        } else if is_continuous_script(ch) {
            out.push((start, i, Tok::Word));
        } else {
            while i < s.len() {
                let c: char = s[i..].chars().next().unwrap();
                if is_ws(c) || is_punct(c) || is_continuous_script(c) {
                    break;
                }
                i += c.len_utf8();
            }
            out.push((start, i, Tok::Word));
        }
    }
    out
}

/// Byte ranges of the tokens the two token lists disagree on (LCS over tokens), expanded over
/// the whitespace *between* adjacent changes (`text.ts:61-100 expandWhitespaces`).
pub fn word_ranges(a: &str, b: &str) -> (Vec<(usize, usize)>, Vec<(usize, usize)>) {
    let ta = tokenize(a);
    let tb = tokenize(b);
    let n = ta.len();
    let m = tb.len();
    // Cap: pathological long lines fall back to “the whole line changed”.
    if n == 0 || m == 0 {
        return (Vec::new(), Vec::new());
    }
    if n.saturating_mul(m) > 400_000 {
        return (vec![(0, a.len())], vec![(0, b.len())]);
    }
    // Classic LCS table on token classes + text.
    let eq = |i: usize, j: usize| ta[i].0 == ta[i].0 && ta[i].2 == tb[j].2 && &a[ta[i].0..ta[i].1] == &b[tb[j].0..tb[j].1];
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] =
                if eq(i, j) { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) };
        }
    }
    let mut changed_a: Vec<(usize, usize)> = Vec::new();
    let mut changed_b: Vec<(usize, usize)> = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if eq(i, j) {
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            changed_a.push((ta[i].0, ta[i].1));
            i += 1;
        } else {
            changed_b.push((tb[j].0, tb[j].1));
            j += 1;
        }
    }
    while i < n {
        changed_a.push((ta[i].0, ta[i].1));
        i += 1;
    }
    while j < m {
        changed_b.push((tb[j].0, tb[j].1));
        j += 1;
    }
    (expand_ws_runs(changed_a, a), expand_ws_runs(changed_b, b))
}

/// Merge adjacent/whitespace-separated change runs into one inner range (IDEA keeps the whole
/// span, punctuation gaps included, when only whitespace matched between the changed tokens).
fn expand_ws_runs(mut runs: Vec<(usize, usize)>, text: &str) -> Vec<(usize, usize)> {
    runs.sort();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (s, e) in runs {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    // Expand over whitespace between neighbours (expandWhitespaces, text.ts:61).
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in out {
        match merged.last_mut() {
            Some(last) => {
                let between = &text[last.1..s];
                if !between.is_empty() && between.chars().all(is_ws) {
                    last.1 = e;
                } else if between.is_empty() {
                    last.1 = last.1.max(e);
                } else {
                    merged.push((s, e));
                }
            }
            None => merged.push((s, e)),
        }
    }
    merged
}

// ---------------------------------------------------------------------------
// Chunk computation (IDEA compareTexts, diffOptions.ts:144-174)
// ---------------------------------------------------------------------------

/// One LCS/alignment op stream → chunk boundaries.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Eq,
    Del,
    Ins,
}

/// Align two line slices under `ignore`. Returns ops over the edit script (classic LCS with a
/// common prefix/suffix strip and a patience-style unique-anchor split so 10k-line files do not
/// blow up; the *chunk* grouping — adjacent non-equal ops — is what the reference counts).
pub(crate) fn align(old: &[String], new: &[String], ignore: IgnorePolicy) -> Vec<Op> {
    let ko: Vec<String> = old.iter().map(|l| ignore.key(l)).collect();
    let kn: Vec<String> = new.iter().map(|l| ignore.key(l)).collect();
    let mut ops = Vec::with_capacity(old.len() + new.len());
    lcs_ops(&ko, &kn, &mut ops);
    ops
}

/// `trimChunks` (diffOptions.ts:113 + comparison/index.ts:204-210 processAdjoining trim): with
/// the `whitespaceAndLines` policy, chunk-edge removed/added line pairs that are both
/// whitespace-only are ignorable and leave the chunk (shown as context between), applied head and
/// tail inward. Post-processing on the chunk spans mirrors the fragment-edge trim directly: the
/// reference trims the *block* edges, which in our model is shifting `from_a/from_b` past the
/// paired whitespace lines.
fn trim_ws_chunks(chunks: &mut Vec<Chunk>, old: &[String], new: &[String]) {
    for ch in chunks.iter_mut() {
        loop {
            let head_ok = ch.from_a < ch.to_a
                && ch.from_b < ch.to_b
                && ws_only(&old[ch.from_a])
                && ws_only(&new[ch.from_b]);
            if !head_ok {
                break;
            }
            ch.from_a += 1;
            ch.from_b += 1;
            if let Some(p) = ch.lines.iter().position(|l| l.kind == LineKind::Removed) {
                ch.lines.remove(p);
            }
            if let Some(p) = ch.lines.iter().position(|l| l.kind == LineKind::Added) {
                ch.lines.remove(p);
            }
        }
        loop {
            let tail_ok = ch.from_a < ch.to_a && ch.from_b < ch.to_b && {
                let la = ch.to_a - 1;
                let lb = ch.to_b - 1;
                ws_only(&old[la]) && ws_only(&new[lb])
            };
            if !tail_ok {
                break;
            }
            ch.to_a -= 1;
            ch.to_b -= 1;
            if let Some(p) = ch.lines.iter().rposition(|l| l.kind == LineKind::Removed) {
                ch.lines.remove(p);
            }
            if let Some(p) = ch.lines.iter().rposition(|l| l.kind == LineKind::Added) {
                ch.lines.remove(p);
            }
        }
    }
    // A fully trimmed chunk disappears (both sides emptied); the gap model absorbs it.
    chunks.retain(|c| c.from_a < c.to_a || c.from_b < c.to_b);
}

/// Non-empty and made only of spaces/tabs: the line `stripSpaces` reduces to "".
fn ws_only(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_ws)
}

fn lcs_ops(a: &[String], b: &[String], out: &mut Vec<Op>) {
    // 1. Common prefix / suffix.
    let mut lo = 0;
    while lo < a.len() && lo < b.len() && a[lo] == b[lo] {
        out.push(Op::Eq);
        lo += 1;
    }
    let mut sa = a.len();
    let mut sb = b.len();
    let mut tail = Vec::new();
    while sa > lo && sb > lo && a[sa - 1] == b[sb - 1] {
        tail.push(Op::Eq);
        sa -= 1;
        sb -= 1;
    }
    let ca = &a[lo..sa];
    let cb = &b[lo..sb];
    align_middle(ca, cb, out);
    out.extend(tail.into_iter().rev());
}

/// Divide between unique anchor lines (patience lite), fall back to LCS-DP on small blocks and a
/// sequential pairing on huge ones.
fn align_middle(a: &[String], b: &[String], out: &mut Vec<Op>) {
    if a.is_empty() {
        out.extend(std::iter::repeat_n(Op::Ins, b.len()));
        return;
    }
    if b.is_empty() {
        out.extend(std::iter::repeat_n(Op::Del, a.len()));
        return;
    }
    // Unique-line anchors (patience): lines occurring exactly once on both sides.
    let mut count_a: HashMap<&String, u32> = HashMap::new();
    for l in a {
        *count_a.entry(l).or_insert(0) += 1;
    }
    let mut count_b: HashMap<&String, u32> = HashMap::new();
    for l in b {
        *count_b.entry(l).or_insert(0) += 1;
    }
    let pos_a: HashMap<&String, usize> = a
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            count_a.get(*l).copied().unwrap_or(0) == 1
                && count_b.get(*l).copied().unwrap_or(0) == 1
                && !l.is_empty()
        })
        .map(|(i, l)| (l, i))
        .collect();
    let mut anchors: Vec<(usize, usize)> = Vec::new();
    for (j, l) in b.iter().enumerate() {
        if let Some(&i) = pos_a.get(l) {
            if anchors.last().is_none_or(|&(pi, _)| pi < i) {
                anchors.push((i, j));
            }
        }
    }
    if !anchors.is_empty() && (a.len() > 64 || b.len() > 64) {
        let mut pa = 0usize;
        let mut pb = 0usize;
        for (i, j) in anchors {
            align_middle(&a[pa..i], &b[pb..j], out);
            out.push(Op::Eq);
            pa = i + 1;
            pb = j + 1;
        }
        align_middle(&a[pa..], &b[pb..], out);
        return;
    }
    if a.len().saturating_mul(b.len()) <= 1_500_000 {
        // Classic LCS table.
        let n = a.len();
        let m = b.len();
        let mut dp = vec![vec![0u32; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                dp[i][j] =
                    if a[i] == b[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < n && j < m {
            if a[i] == b[j] {
                out.push(Op::Eq);
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                out.push(Op::Del);
                i += 1;
            } else {
                out.push(Op::Ins);
                j += 1;
            }
        }
        out.extend(std::iter::repeat_n(Op::Del, n - i));
        out.extend(std::iter::repeat_n(Op::Ins, m - j));
        return;
    }
    // Huge unrelated block: the reference bounds the work with a coarser diff too
    // (`scanLimit: 500`, diffOptions.ts:159-160). Pair sequentially.
    let both = a.len().min(b.len());
    for _ in 0..both {
        out.push(Op::Del);
        out.push(Op::Ins);
    }
    out.extend(std::iter::repeat_n(Op::Del, a.len() - both));
    out.extend(std::iter::repeat_n(Op::Ins, b.len() - both));
}

/// The chunks (differences) an op stream yields, with numbers and word ranges already attached.
pub(crate) fn chunks_from_ops(old: &[String], new: &[String], ops: &[Op], highlight: HighlightPolicy) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut ia = 0usize; // 0-based old line
    let mut ib = 0usize; // 0-based new line
    let mut i = 0usize;
    while i < ops.len() {
        if ops[i] == Op::Eq {
            ia += 1;
            ib += 1;
            i += 1;
            continue;
        }
        let from_a = ia;
        let from_b = ib;
        let start = i;
        while i < ops.len() && ops[i] != Op::Eq {
            match ops[i] {
                Op::Del => ia += 1,
                Op::Ins => ib += 1,
                Op::Eq => unreachable!(),
            }
            i += 1;
        }
        let to_a = ia;
        let to_b = ib;
        let mut lines: Vec<DiffLine> = Vec::new();
        // Removed lines first, then added — the unified view's order (DiffMode::Unified:
        // “removed lines above the added lines that replace them”).
        let del: Vec<usize> =
            (start..i).filter(|&x| ops[x] == Op::Del).scan(from_a, |s, _| {
                let v = *s;
                *s += 1;
                Some(v)
            }).collect();
        let ins: Vec<usize> =
            (start..i).filter(|&x| ops[x] == Op::Ins).scan(from_b, |s, _| {
                let v = *s;
                *s += 1;
                Some(v)
            }).collect();
        for &la in &del {
            lines.push(DiffLine {
                kind: LineKind::Removed,
                old: Some(la as u32 + 1),
                new: None,
                text: old[la].clone(),
                ranges: Vec::new(),
            });
        }
        for &lb in &ins {
            lines.push(DiffLine {
                kind: LineKind::Added,
                old: None,
                new: Some(lb as u32 + 1),
                text: new[lb].clone(),
                ranges: Vec::new(),
            });
        }
        // Word fragments on paired lines (index pairing; reference splits blocks by matched
        // newlines/first words, byWord.ts:136-140 — same result for the common 1↔1, n↔n cases).
        if highlight == HighlightPolicy::Words {
            let pairs = del.len().min(ins.len());
            for p in 0..pairs {
                let (ra, rb) = word_ranges(&old[del[p]], &new[ins[p]]);
                let di = p; // removed lines come first in display order
                let ii = del.len() + p;
                lines[di].ranges = ra;
                lines[ii].ranges = rb;
            }
        }
        chunks.push(Chunk { from_a, to_a, from_b, to_b, lines });
    }
    chunks
}

// ---------------------------------------------------------------------------
// The model
// ---------------------------------------------------------------------------

/// Raw insights of the pair (`getDiffInsights`, diffOptions.ts:123-130, 148-151).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Insights {
    /// `whitespaceOnly`: texts differ, but agree once every `[ \t\n]` is removed.
    pub whitespace_only: bool,
    /// `moves.length` — moved blocks (findMovedBlocks port is deferred; always 0, NOTE).
    pub moves: usize,
}

/// A diff and everything about how it is shown.
#[derive(Clone, Debug)]
pub struct DiffModel {
    pub opts: DiffViewOptions,
    pub old_text: String,
    pub new_text: String,
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub chunks: Vec<Chunk>,
    pub gaps: Vec<Gap>,
    pub insights: Insights,
    /// `fs_probe` answer for the right side (g10 item list: binary banner + `Binary content`).
    pub binary: bool,
    /// W6 shell-side: the placeholder state before the side loads landed (the reference hides the
    /// host and shows a spinner until `ready`, DiffEditor.tsx:1223-1226, 363).
    pub loading: bool,
}

impl DiffModel {
    /// Build from the two whole texts (the reference loads both sides through `vcs_file_at` /
    /// `fs_read_text`, `diffInput.ts:202-215`, then diffs them). CRLF is normalised to LF for the
    /// line model like CodeMirror does (`Text.of(text.split(/\r?\n/))`, DiffEditor.tsx:782).
    pub fn build(old_text: &str, new_text: &str, opts: DiffViewOptions) -> DiffModel {
        let old_lines = split_lf(old_text);
        let new_lines = split_lf(new_text);
        let ops = align(&old_lines, &new_lines, opts.ignore);
        let mut chunks = chunks_from_ops(&old_lines, &new_lines, &ops, opts.highlight);
        if opts.ignore == IgnorePolicy::WhitespaceAndLines {
            trim_ws_chunks(&mut chunks, &old_lines, &new_lines);
        }
        let gaps = compute_gaps(&chunks, old_lines.len(), new_lines.len(), opts.collapse);
        let whitespace_only = old_text != new_text && strip_spaces(old_text) == strip_spaces(new_text);
        DiffModel {
            old_text: old_text.to_string(),
            new_text: new_text.to_string(),
            old_lines,
            new_lines,
            opts,
            chunks,
            gaps,
            insights: Insights { whitespace_only, moves: 0 },
            binary: false,
            loading: false,
        }
    }

    /// Count of differences = chunks of the RIGHT pane (behaviour: “Count = chunks of the RIGHT
    /// pane”, g10 counter item).
    pub fn count(&self) -> usize {
        self.chunks.len()
    }

    /// `current` per `updateChunkInfo` (DiffEditor.tsx:333-348): the chunk under the right-pane
    /// caret line, `-1` when the caret sits outside any chunk.
    pub fn current(&self, caret_line: Option<usize>) -> i64 {
        let Some(c) = caret_line else { return -1 };
        self.chunks.iter().position(|ch| ch.from_b <= c && c <= ch.to_b.max(ch.from_b)).map(|i| i as i64).unwrap_or(-1)
    }

    /// The counter text, exactly DiffEditor.tsx:1137-1159 (catalog keys verbatim, en identity).
    pub fn counter_text(&self, caret_line: Option<usize>) -> String {
        if self.binary {
            return "Binary content".to_string();
        }
        if self.loading {
            return String::new(); // `!ready` renders nothing (line 1139-1140)
        }
        let count = self.count();
        let current = self.current(caret_line);
        if count == 0 {
            if self.old_text == self.new_text {
                return "Contents are identical".to_string();
            }
            if eol_only(&self.old_text, &self.new_text) {
                return "Contents differ only in line separators".to_string();
            }
            if self.insights.whitespace_only {
                return "Whitespace-only changes".to_string();
            }
            return "No differences".to_string();
        }
        let mut s = if current >= 0 {
            format!("{} of {count} differences", current + 1)
        } else if count == 1 {
            "1 difference".to_string()
        } else {
            format!("{count} differences")
        };
        if self.insights.whitespace_only {
            s.push_str(" · Whitespace-only changes");
        }
        // moved-block suffix (DiffEditor.tsx:1155-1158) deferred with findMovedBlocks (NOTE).
        s
    }

    /// `step(dir)` (DiffEditor.tsx:650-709) in the right pane: the next/previous chunk strictly
    /// past the caret (`start(c) > head` / `< head`, line 660) — NO wrap; past the boundary the
    /// reference enters the two-press next-file protocol, otherwise nothing happens.
    pub fn step(&self, caret_line: Option<usize>, dir: i8) -> Step {
        if self.chunks.is_empty() {
            return Step::Empty;
        }
        // Without a caret yet the pane is at the document start (CodeMirror fresh selection =
        // line 0): forward finds the FIRST chunk, backward is already past the first → Boundary.
        let head = caret_line.unwrap_or(0);
        if dir > 0 {
            if let Some((i, ch)) = self.chunks.iter().enumerate().find(|(_, c)| c.from_b > head) {
                return Step::Chunk(i, ch.from_b);
            }
        } else if let Some((i, ch)) = self.chunks.iter().enumerate().rev().find(|(_, c)| c.from_b < head) {
            return Step::Chunk(i, ch.from_b);
        }
        Step::Boundary(dir)
    }

    /// Reveal the first/last difference (diffInput `reveal:"first"|"last"`,
    /// `DiffEditor.tsx:591-616`): caret target line on the right side.
    pub fn reveal(&self, first: bool) -> Option<(usize, usize)> {
        let ch = if first { self.chunks.first() } else { self.chunks.last() }?;
        Some((0, ch.from_b))
    }

    /// One expander click: reveal the next [`EXPAND_STEP`] lines from the top of the gap on BOTH
    /// sides (behaviour 76: expanding in one pane expands the mapped position in the other).
    pub fn expand_gap(&mut self, gap: usize) {
        if let Some(g) = self.gaps.get_mut(gap) {
            g.revealed = (g.revealed + EXPAND_STEP).min(g.len().saturating_sub(2 * COLLAPSE_MARGIN));
        }
    }

    /// All gap rows expanded fully (the gear menu / Collapse toggle off path).
    pub fn set_collapse(&mut self, on: bool) {
        self.opts.collapse = on;
        for g in &mut self.gaps {
            g.revealed = if on { 0 } else { g.len() };
        }
        // Rebuild the gap geometry for the new mode.
        self.gaps = compute_gaps(&self.chunks, self.old_lines.len(), self.new_lines.len(), on);
    }

    /// The unified rows of the whole file.
    pub fn rows(&self) -> Vec<Row> {
        let mut out: Vec<Row> = Vec::new();
        let mut ia = 0usize;
        let mut ib = 0usize;
        for (ci, ch) in self.chunks.iter().enumerate() {
            self.push_gap_rows(&mut out, ia, ch.from_a, ib, ch.from_b, ci);
            for l in &ch.lines {
                out.push(Row::Line(l.clone()));
            }
            ia = ch.to_a;
            ib = ch.to_b;
        }
        self.push_gap_rows(&mut out, ia, self.old_lines.len(), ib, self.new_lines.len(), self.chunks.len());
        out
    }

    fn push_gap_rows(&self, out: &mut Vec<Row>, oa: usize, na: usize, ob: usize, _nb: usize, gap: usize) {
        let run = na - oa;
        if run == 0 {
            return;
        }
        let g = &self.gaps[gap];
        let collapsed = self.opts.collapse && run >= COLLAPSE_MIN_SIZE;
        let top = if collapsed { COLLAPSE_MARGIN + g.revealed.min(run.saturating_sub(COLLAPSE_MARGIN)) } else { run };
        let bottom = if collapsed { (COLLAPSE_MARGIN).min(run.saturating_sub(top)) } else { 0 };
        for k in 0..top {
            out.push(Row::Line(context_line(&self.old_lines, oa + k, &self.new_lines, ob + k)));
        }
        if g.hidden_as(collapsed) > 0 {
            out.push(Row::GapRow { gap });
        }
        for k in 0..bottom {
            let off = run - bottom + k;
            out.push(Row::Line(context_line(&self.old_lines, oa + off, &self.new_lines, ob + off)));
        }
    }

    /// The split rows: changed pairs share a row, unpaired lines get a `Blank` opposite
    /// (default unaligned view — each pane scrolls itself; the divider joins the changes,
    /// behaviour/diffScroll.ts:184-320, arrows deferred NOTE).
    pub fn rows_split(&self) -> Vec<SplitRow> {
        let mut out: Vec<SplitRow> = Vec::new();
        let mut ia = 0usize;
        let mut ib = 0usize;
        for (ci, ch) in self.chunks.iter().enumerate() {
            push_split_gap(&mut out, self, ia, ch.from_a, ib, ch.from_b, ci, &self.gaps[ci]);
            let del: Vec<&DiffLine> = ch.lines.iter().filter(|l| l.kind == LineKind::Removed).collect();
            let ins: Vec<&DiffLine> = ch.lines.iter().filter(|l| l.kind == LineKind::Added).collect();
            let pairs = del.len().max(ins.len());
            for p in 0..pairs {
                out.push(SplitRow {
                    left: del.get(p).map(|l| Cell::Line((*l).clone())).unwrap_or(Cell::Blank),
                    right: ins.get(p).map(|l| Cell::Line((*l).clone())).unwrap_or(Cell::Blank),
                    gap: None,
                });
            }
            ia = ch.to_a;
            ib = ch.to_b;
        }
        push_split_gap(
            &mut out,
            self,
            ia,
            self.old_lines.len(),
            ib,
            self.new_lines.len(),
            self.chunks.len(),
            self.gaps.last().unwrap(),
        );
        out
    }

    /// Navigation order = chunk order by `from_b` (chunks are built in document order; F7 walks
    /// them forward, Shift+F7 back).
    pub fn nav_order(&self) -> Vec<usize> {
        (0..self.chunks.len()).collect()
    }
}

fn push_split_gap(out: &mut Vec<SplitRow>, m: &DiffModel, oa: usize, na: usize, ob: usize, _nb: usize, gap: usize, g: &Gap) {
    let run = na - oa;
    if run == 0 {
        return;
    }
    let collapsed = m.opts.collapse && run >= COLLAPSE_MIN_SIZE;
    let top = if collapsed { COLLAPSE_MARGIN + g.revealed.min(run.saturating_sub(COLLAPSE_MARGIN)) } else { run };
    let bottom = if collapsed { COLLAPSE_MARGIN.min(run.saturating_sub(top)) } else { 0 };
    for k in 0..top {
        out.push(SplitRow {
            left: Cell::Line(context_line(&m.old_lines, oa + k, &m.new_lines, ob + k)),
            right: Cell::Line(context_line(&m.old_lines, oa + k, &m.new_lines, ob + k)),
            gap: None,
        });
    }
    if g.hidden_as(collapsed) > 0 {
        out.push(SplitRow { left: Cell::Blank, right: Cell::Blank, gap: Some(gap) });
    }
    for k in 0..bottom {
        let off = run - bottom + k;
        out.push(SplitRow {
            left: Cell::Line(context_line(&m.old_lines, oa + off, &m.new_lines, ob + off)),
            right: Cell::Line(context_line(&m.old_lines, oa + off, &m.new_lines, ob + off)),
            gap: None,
        });
    }
}

fn context_line(old: &[String], a: usize, new: &[String], b: usize) -> DiffLine {
    let text = old.get(a).cloned().or_else(|| new.get(b).cloned()).unwrap_or_default();
    DiffLine {
        kind: LineKind::Context,
        old: (a < old.len()).then_some(a as u32 + 1),
        new: (b < new.len()).then_some(b as u32 + 1),
        text,
        ranges: Vec::new(),
    }
}

/// The unchanged runs before/between/after chunks (G10 collapsed-lines widget). Leading and
/// trailing regions count too; the reference collapses “a run of >=6 unchanged lines between
/// chunks (and after the last chunk to the document end)” — the leading run behaves the same in
/// the library, NOTE on the exact reference wording.
pub fn compute_gaps(chunks: &[Chunk], old_len: usize, new_len: usize, collapse: bool) -> Vec<Gap> {
    let mut gaps = Vec::with_capacity(chunks.len() + 1);
    let mut oa = 0usize;
    let mut ob = 0usize;
    let push = |gaps: &mut Vec<Gap>, oa: usize, na: usize, ob: usize, nb: usize, index: usize| {
        gaps.push(Gap { index, old_from: oa, old_to: na, new_from: ob, new_to: nb, revealed: 0 });
    };
    for (i, ch) in chunks.iter().enumerate() {
        push(&mut gaps, oa, ch.from_a, ob, ch.from_b, i);
        oa = ch.to_a;
        ob = ch.to_b;
    }
    push(&mut gaps, oa, old_len, ob, new_len, chunks.len());
    let _ = collapse; // geometry is always kept; the renderer consults opts.collapse (expand state
                      // lives on the gaps, so toggling collapse does not lose revealed ranges)
    gaps
}

fn split_lf(text: &str) -> Vec<String> {
    // CodeMirror `Text.of(text.split(/\r?\n/))` semantics.
    text.split("\r\n").flat_map(|s| s.split('\n').map(|x| x.to_string())).collect()
}

/// `eolOnly` (DiffEditor.tsx:1021-1022): texts differ, normalized they agree.
pub fn eol_only(a: &str, b: &str) -> bool {
    a != b && a.replace("\r\n", "\n").replace('\r', "\n") == b.replace("\r\n", "\n").replace('\r', "\n")
}

/// `detectLineEnding` (diffInput.ts:224-239): the dominant separator, `lf` for ties.
pub fn detect_line_ending(text: &str) -> &'static str {
    let mut lf = 0;
    let mut crlf = 0;
    let mut cr = 0;
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\n' => lf += 1,
            b'\r' => {
                if i + 1 < b.len() && b[i + 1] == b'\n' {
                    crlf += 1;
                    i += 1;
                } else {
                    cr += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if lf >= crlf && lf >= cr {
        "lf"
    } else if crlf >= cr {
        "crLf"
    } else {
        "cr"
    }
}

/// `lineEndingBadge` (diffInput.ts:241-258): the separators actually present — a `"\r\n|\r|\n"`
/// scan, so CRLF never also counts as LF — joined `" / "` in the order LF, CRLF, CR, `"LF"` when
/// the text has no breaks at all.
pub fn line_ending_badge(text: &str) -> String {
    let b = text.as_bytes();
    let (mut lf, mut crlf, mut cr) = (false, false, false);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\r' => {
                if i + 1 < b.len() && b[i + 1] == b'\n' {
                    crlf = true;
                    i += 1;
                } else {
                    cr = true;
                }
            }
            b'\n' => lf = true,
            _ => {}
        }
        i += 1;
    }
    let mut parts: Vec<&str> = Vec::new();
    if lf {
        parts.push("LF");
    }
    if crlf {
        parts.push("CRLF");
    }
    if cr {
        parts.push("CR");
    }
    if parts.is_empty() {
        "LF".to_string()
    } else {
        parts.join(" / ")
    }
}

/// `liveSideText` (diffInput.ts:246-248): reconstruct a normalized text with its separator.
pub fn live_side_text(text: &str, ending: &str) -> String {
    let sep = match ending {
        "crLf" => "\r\n",
        "cr" => "\r",
        _ => "\n",
    };
    text.replace('\n', sep)
}

// ---------------------------------------------------------------------------
// Inputs / title / tab key (diffInput.ts:11-130)
// ---------------------------------------------------------------------------

/// `DiffSide` (diffInput.ts:11-20).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffSide {
    /// File content at a git revision (`HEAD`, `:0` = index, a commit id, `<id>^`).
    Rev { rev: String, path: Option<String>, label: Option<String> },
    /// The working file (unsaved editor buffer included).
    Worktree { label: Option<String> },
    /// Another file on disk (Compare With… / Compare Files).
    File { path: String, label: Option<String> },
    /// Fixed text.
    Text { text: String, label: String },
    /// A Local History revision.
    History { id: String, label: String },
}

/// `DiffData` (diffInput.ts:33-62), the viewer input; `chain` is a list of sibling inputs the
/// host keeps by key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffData {
    pub path: String,
    pub left: DiffSide,
    pub right: DiffSide,
    pub line: Option<usize>,
    pub line_side: Option<SideTag>,
    pub title: Option<String>,
    pub reveal: Option<Reveal>,
    pub embedded: bool,
    pub mode: Option<DiffMode>,
    pub chain: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideTag {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    First,
    Last,
}

impl DiffData {
    /// `sideKey` (diffInput.ts:66-79).
    pub fn side_key(s: &DiffSide) -> String {
        match s {
            DiffSide::Rev { rev, path, .. } => format!("rev:{rev}:{}", path.clone().unwrap_or_default()),
            DiffSide::Worktree { .. } => "wt".into(),
            DiffSide::File { path, .. } => format!("file:{path}"),
            DiffSide::Text { text, label } => format!("text:{label}:{}", text_hash(text)),
            DiffSide::History { id, .. } => format!("hist:{id}"),
        }
    }

    /// `diffKey` (diffInput.ts:105) — the editor tab key.
    pub fn key(&self) -> String {
        format!("diff:{}:{}:{}", self.path, Self::side_key(&self.left), Self::side_key(&self.right))
    }

    /// `diffTitle` (diffInput.ts:126-130). NOTE: verified there is no "Diff of …" form in the
    /// reference — the tab title is `name (HEAD ↔ Your version)` for a working diff.
    pub fn title(&self) -> String {
        if let Some(t) = &self.title {
            return t.clone();
        }
        if let DiffSide::File { path, .. } = &self.left {
            return format!("{} \u{2194} {}", base_name(path), base_name(&self.path));
        }
        format!("{} ({} \u{2194} {})", base_name(&self.path), side_label(&self.left), side_label(&self.right))
    }

    /// `workingDiffData` (diffInput.ts:137-154): the Local-Changes default. `kind` here is the
    /// effective status kind (`untracked`/`added`/`deleted`/…); `renamed_from` fills the HEAD path.
    pub fn working(path: &str, kind: Option<&str>, renamed_from: Option<&str>, side: Option<&str>) -> DiffData {
        let (left, right) = match side {
            Some("staged") => (
                DiffSide::Rev { rev: "HEAD".into(), path: None, label: None },
                DiffSide::Rev { rev: ":0".into(), path: None, label: Some("Index".into()) },
            ),
            Some("unstaged") => (
                DiffSide::Rev { rev: ":0".into(), path: None, label: Some("Index".into()) },
                DiffSide::Worktree { label: None },
            ),
            _ => {
                let l = match kind {
                    Some("untracked") | Some("added") => DiffSide::Text { text: String::new(), label: "(does not exist)".into() },
                    _ => match renamed_from {
                        Some(from) => DiffSide::Rev {
                            rev: "HEAD".into(),
                            path: Some(format!("{}{}", "", from.replace('/', "\\"))),
                            label: Some(format!("HEAD ({from})")),
                        },
                        None => DiffSide::Rev { rev: "HEAD".into(), path: None, label: None },
                    },
                };
                let r = match kind {
                    Some("deleted") => DiffSide::Text { text: String::new(), label: "(deleted)".into() },
                    _ => DiffSide::Worktree { label: None },
                };
                (l, r)
            }
        };
        DiffData {
            path: path.to_string(),
            left,
            right,
            line: None,
            line_side: None,
            title: None,
            reveal: None,
            embedded: false,
            mode: None,
            chain: Vec::new(),
        }
    }

    /// `isWorktree` (diffInput.ts:217).
    pub fn is_worktree(s: &DiffSide) -> bool {
        matches!(s, DiffSide::Worktree { .. })
    }

    /// `sideFile(...) ?? sideFile(...)`-style source (DiffEditor.tsx:713): the file a diff's
    /// caret "jumps to" — either file-backed side, right preferred by jumpToSource (736).
    pub fn source(&self) -> Option<String> {
        DiffData::side_file(&self.right, &self.path).or_else(|| DiffData::side_file(&self.left, &self.path))
    }

    /// True when the working copy of the right side is unreadable (the binary probe answer):
    /// the model carries the flag instead (set by the loader), so callers keep it stable across
    /// option rebuilds only for genuinely-binary inputs.
    pub fn right_is_missing(&self) -> bool {
        false
    }

    /// `canStage` gate helper (DiffEditor.tsx:1026): left is a revision side.
    pub fn left_is_rev(&self) -> bool {
        matches!(self.left, DiffSide::Rev { .. })
    }

    /// `isIndex` (diffInput.ts:221).
    pub fn is_index(s: &DiffSide) -> bool {
        matches!(s, DiffSide::Rev { rev, .. } if rev == ":0" || rev == ":")
    }

    /// `sideFile` (diffInput.ts:219-220): a side backed by a file on disk.
    pub fn side_file(s: &DiffSide, path: &str) -> Option<String> {
        match s {
            DiffSide::Worktree { .. } => Some(path.to_string()),
            DiffSide::File { path: p, .. } => Some(p.clone()),
            _ => None,
        }
    }
}

/// `sideLabel` (diffInput.ts:88-103).
pub fn side_label(s: &DiffSide) -> String {
    match s {
        DiffSide::Rev { rev, label, .. } => {
            if let Some(l) = label {
                return l.clone();
            }
            if rev == "HEAD" {
                "HEAD".into()
            } else if rev == ":0" || rev == ":" {
                "Staged (index)".into()
            } else if rev.chars().count() >= 40 {
                rev.chars().take(8).collect()
            } else {
                rev.clone()
            }
        }
        DiffSide::Worktree { label } => label.clone().unwrap_or_else(|| "Your version".into()),
        DiffSide::File { path, label } => label.clone().unwrap_or_else(|| path.clone()),
        DiffSide::Text { label, .. } | DiffSide::History { label, .. } => label.clone(),
    }
}

/// `textHash` (diffInput.ts:82-86): FNV-1a over UTF-16 code units (JS iterates UTF-16 in that
/// loop; matching it byte-for-byte keeps keys identical across the two implementations for the
/// BMP — the shell feeds the same texts, collisions stay tolerable the same way).
pub fn text_hash(text: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for u in text.encode_utf16() {
        h ^= u as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    to_base36(h)
}

fn to_base36(mut v: u32) -> String {
    if v == 0 {
        return "0".into();
    }
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while v > 0 {
        out.push(digits[(v % 36) as usize]);
        v /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// `baseName` (model.ts): last path segment, either separator.
pub fn base_name(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

// ---------------------------------------------------------------------------
// Staging map (DiffEditor.tsx:776-803 + hunks.ts:90-107)
// ---------------------------------------------------------------------------

/// The subset of `ide_vcs::LineHunk` the overlap map needs (crates/ide-vcs/src/lib.rs:61-70:
/// 0-based `start`, current-text lines `[start, start+lines)`; a deletion has `lines == 0` and
/// `start` = the line now following the removed block).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HunkRef {
    pub start: u32,
    pub lines: u32,
    pub old_start: u32,
    pub old_lines: u32,
}

/// `hunksOverlapping` (hunks.ts:90-107): backend hunk indices that overlap a diff chunk given as
/// 0-based line ranges. The caller passes `fromA = toA = -1` when the left side is not the index
/// (stageChunk, DiffEditor.tsx:787-793).
pub fn hunks_overlapping(hunks: &[HunkRef], from_a: i64, to_a: i64, from_b: i64, to_b: i64) -> Vec<u32> {
    fn overlaps(s1: i64, e1: i64, s2: i64, e2: i64) -> bool {
        if s1 == e1 && s2 == e2 {
            return s1 == s2;
        }
        if s1 == e1 {
            return s2 <= s1 && s1 <= e2;
        }
        if s2 == e2 {
            return s1 <= s2 && s2 <= e1;
        }
        s1 < e2 && s2 < e1
    }
    let mut out = Vec::new();
    for (i, h) in hunks.iter().enumerate() {
        let b = overlaps(h.start as i64, (h.start + h.lines) as i64, from_b, to_b);
        let a = overlaps(h.old_start as i64, (h.old_start + h.old_lines) as i64, from_a, to_a);
        if a || b {
            out.push(i as u32);
        }
    }
    out
}

/// The chunk line ranges `chunkLines` feeds to the overlap map (0-based, half-open on both sides).
pub fn chunk_lines(ch: &Chunk) -> (i64, i64, i64, i64) {
    (ch.from_a as i64, ch.to_a as i64, ch.from_b as i64, ch.to_b as i64)
}

// ---------------------------------------------------------------------------
// Navigation result
// ---------------------------------------------------------------------------

/// `step(dir)` outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Move to chunk `i`; the caret lands on its first right-side line (0-based).
    Chunk(usize, usize),
    /// Past the last/first difference — the two-press boundary protocol with the hint
    /// `Press again to go to the next file` / `…previous file` (DiffEditor.tsx:661-671, 1240-1244).
    Boundary(i8),
    /// Nothing to navigate.
    Empty,
}

impl Step {
    pub fn hint(dir: i8) -> &'static str {
        if dir > 0 {
            "Press again to go to the next file"
        } else {
            "Press again to go to the previous file"
        }
    }
}

// ---------------------------------------------------------------------------
// Split layout (behaviour 81: a 30px divider between the panes; the arrow strip floats there)
// ---------------------------------------------------------------------------

/// The split-mode x geometry inside a viewer of width `view_w`: (pane_w, left_x, divider_x,
/// right_x). The reference gives both panes the remaining width (`min-width:0` flex 1/1,
/// DiffEditor.module.css:139-143) with the divider between.
pub fn split_layout(view_w: f32) -> (f32, f32, f32, f32) {
    let pane = ((view_w - DIVIDER_W) / 2.0).max(0.0);
    (pane, 0.0, pane, pane + DIVIDER_W)
}

// ---------------------------------------------------------------------------
// Unified patch parsing (vcs_diff_text / commit diffs reuse this)
// ---------------------------------------------------------------------------

/// One file of a parsed unified patch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchFile {
    pub old_path: Option<String>,
    pub new_path: Option<String>,
    pub binary: bool,
    pub hunks: Vec<PatchHunk>,
}

/// A `@@ -a,b +c,d @@` hunk with its lines (1-based numbers, as the patch states).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchHunk {
    pub old_start: u32,
    pub old_count: u32,
    pub new_start: u32,
    pub new_count: u32,
    pub section: String,
    pub lines: Vec<DiffLine>,
}

/// Parse `git diff`-style unified text into the hunk model (the reference's chunk list of a
/// parsed patch; used when only a patch string is available, e.g. commit-file diffs later).
pub fn parse_unified(patch: &str) -> Vec<PatchFile> {
    let mut files: Vec<PatchFile> = Vec::new();
    let mut cur: Option<PatchFile> = None;
    let mut old_n: u32 = 0;
    let mut new_n: u32 = 0;
    for line in patch.split('\n') {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            // Flush the previous file first (one header per file).
            if let Some(f) = cur.take() {
                files.push(f);
            }
            let mut it = rest.splitn(2, " b/");
            let oldp = it.next().and_then(|s| s.strip_prefix("a/")).map(str::to_string);
            let newp = it.next().map(str::to_string);
            cur = Some(PatchFile { old_path: oldp, new_path: newp, binary: false, hunks: Vec::new() });
            continue;
        }
        if line.starts_with("---") {
            let f = cur.get_or_insert_with(|| PatchFile { old_path: None, new_path: None, binary: false, hunks: Vec::new() });
            if line.trim_end() == "--- /dev/null" {
                // Added file: no old side (clear the path the `diff --git` header guessed).
                f.old_path = None;
            } else if let Some(p) = line.strip_prefix("--- ").and_then(|s| s.strip_prefix("a/")) {
                if !p.ends_with("/dev/null") {
                    f.old_path = Some(p.to_string());
                }
            }
            continue;
        }
        if line.starts_with("+++") {
            let f = cur.get_or_insert_with(|| PatchFile { old_path: None, new_path: None, binary: false, hunks: Vec::new() });
            if line.trim_end() == "+++ /dev/null" {
                // Deleted file: no new side.
                f.new_path = None;
            } else if let Some(p) = line.strip_prefix("+++ ").and_then(|s| s.strip_prefix("b/")) {
                if !p.ends_with("/dev/null") {
                    f.new_path = Some(p.to_string());
                }
            }
            continue;
        }
        if line.starts_with("Binary files") || line == "GIT binary patch" {
            if let Some(f) = cur.as_mut() {
                f.binary = true;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("@@ ") {
            let (range, section) = rest.split_once(" @@").unwrap_or((rest, ""));
            // git writes `@@ -a,b +c,d @@ <context>`: the function line follows a space, which
            // is part of the header separator, not the context (DiffParser drops it).
            let section = section.strip_prefix(' ').unwrap_or(section);
            let mut parts = range.split_whitespace();
            let parse_end = |s: &str| -> (u32, u32) {
                let s = s.trim_start_matches(['-', '+']);
                match s.split_once(',') {
                    Some((a, b)) => (a.parse().unwrap_or(1), b.parse().unwrap_or(1)),
                    None => (s.parse().unwrap_or(1), 1),
                }
            };
            let (os, oc) = parts.next().map(parse_end).unwrap_or((1, 0));
            let (ns, nc) = parts.next().map(parse_end).unwrap_or((1, 0));
            old_n = if oc == 0 { os + 1 } else { os };
            new_n = if nc == 0 { ns + 1 } else { ns };
            let f = cur.get_or_insert_with(|| PatchFile { old_path: None, new_path: None, binary: false, hunks: Vec::new() });
            f.hunks.push(PatchHunk { old_start: os, old_count: oc, new_start: ns, new_count: nc, section: section.to_string(), lines: Vec::new() });
            continue;
        }
        if line.starts_with("\\ No newline") {
            if let Some(h) = cur.as_mut().and_then(|f| f.hunks.last_mut()).and_then(|h| h.lines.last_mut()) {
                h.ranges.clear(); // no newline marker does not add word ranges; NOTE minimal
            }
            continue;
        }
        let Some(f) = cur.as_mut() else { continue };
        let Some(h) = f.hunks.last_mut() else { continue };
        if let Some(t) = line.strip_prefix('+') {
            h.lines.push(DiffLine { kind: LineKind::Added, old: None, new: Some(new_n), text: t.to_string(), ranges: Vec::new() });
            new_n += 1;
        } else if let Some(t) = line.strip_prefix('-') {
            h.lines.push(DiffLine { kind: LineKind::Removed, old: Some(old_n), new: None, text: t.to_string(), ranges: Vec::new() });
            old_n += 1;
        } else if let Some(t) = line.strip_prefix(' ') {
            h.lines.push(DiffLine { kind: LineKind::Context, old: Some(old_n), new: Some(new_n), text: t.to_string(), ranges: Vec::new() });
            old_n += 1;
            new_n += 1;
        } else if line.is_empty() {
            // A context line that was empty in the file (" " minus the marker).
            h.lines.push(DiffLine { kind: LineKind::Context, old: Some(old_n), new: Some(new_n), text: String::new(), ranges: Vec::new() });
            old_n += 1;
            new_n += 1;
        }
    }
    if let Some(f) = cur {
        files.push(f);
    }
    files
}

/// Load/save helper used by the app to keep the diff input → tab mapping (chain neighbour of a
/// reveal request, diffInput.ts:117-124 — pure here).
pub fn chain_neighbour(chain: &[String], current: &str, dir: i32) -> Option<String> {
    let idx = chain.iter().position(|k| k == current)?;
    let next = idx as i64 + i64::from(dir);
    chain.get(next as usize).cloned()
}

/// The options config-dir path helper lives app-side; this keeps `diff.rs` IO-light, but the
/// save/load pair needs one — a thin wrapper so tests can round-trip through a temp dir.
pub fn options_file(dir: &Path) -> PathBuf {
    dir.join("diff-options.json")
}

/// Serialize the viewer model back to a unified patch (Copy Diff for Clipboard; ide-vcs' own
/// unified writer is crate-internal, so the shell serializes from the chunks — header lines in
/// `git diff` shape, both side numbers per hunk).
pub fn unified_patch(m: &DiffModel, data: &DiffData) -> String {
    let mut out = String::new();
    if m.binary {
        return out;
    }
    out.push_str(&format!("diff --git a/{0} b/{0}\n", data.path));
    out.push_str(&format!("--- a/{}\n", data.path));
    out.push_str(&format!("+++ b/{}\n", data.path));
    for ch in &m.chunks {
        let oa = ch.from_a as u32 + 1;
        let oc = (ch.to_a - ch.from_a) as u32;
        let nb = ch.from_b as u32 + 1;
        let nc = (ch.to_b - ch.from_b) as u32;
        out.push_str(&format!("@@ -{} +{} @@\n", range(oa, oc), range(nb, nc)));
        for l in &ch.lines {
            match l.kind {
                LineKind::Removed => out.push_str(&format!("-{}\n", l.text)),
                LineKind::Added => out.push_str(&format!("+{}\n", l.text)),
                LineKind::Context => out.push_str(&format!(" {}\n", l.text)),
            }
        }
    }
    out
}

/// `-a` / `-a,b` the way patches write them.
fn range(start: u32, count: u32) -> String {
    if count <= 1 {
        format!("{start}")
    } else {
        format!("{start},{count}")
    }
}

// ---------------------------------------------------------------------------
// Tests (pure model; the W6 checklist items name the spec line they pin)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn text(v: &[&str]) -> String {
        format!("{}\n", v.join("\n"))
    }

    #[test]
    fn w6_chunks_and_numbers_both_sides() {
        // Two changed regions between long unchanged runs; numbers must be 1-based per side.
        let old = text(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n"]);
        let new = text(&["a", "B", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "N"]);
        let mut o = DiffViewOptions::default();
        o.collapse = false;
        let m = DiffModel::build(&old, &new, o);
        assert_eq!(m.count(), 2);
        assert_eq!(m.chunks[0].from_b, 1);
        assert_eq!(m.chunks[0].lines[0].kind, LineKind::Removed);
        assert_eq!(m.chunks[0].lines[0].old, Some(2));
        assert_eq!(m.chunks[1].lines[1].new, Some(14));
    }

    #[test]
    fn w6_counter_icu_exact_forms() {
        // `{count} difference(s)` / `{current} of {count} differences` (DiffEditor.tsx:1149-1153,
        // zh.json keys prove the ICU shape).
        let opts = DiffViewOptions { collapse: false, ..Default::default() };
        let m1 = DiffModel::build(&text(&["x\none"]), &text(&["x\ntwo"]), opts);
        assert_eq!(m1.counter_text(None), "1 difference");
        let m2 = DiffModel::build(&text(&["x\n1\n2\n3\n4\n5\n6\n7\n8\nold\nz"]), &text(&["x\n1\n2\n3\n4\n5\n6\n7\n8\nnew\nz"]), opts);
        assert_eq!(m2.count(), 1);
        assert_eq!(m2.counter_text(None), "1 difference");
        let m3 = DiffModel::build(&text(&["0a", "1", "2", "3", "4", "5", "6", "7", "8", "old", "z"]), &text(&["0b", "1", "2", "3", "4", "5", "6", "7", "8", "new", "z"]), opts);
        assert_eq!(m3.count(), 2);
        let caret = m3.chunks[1].from_b;
        assert_eq!(m3.counter_text(Some(caret)), format!("2 of {} differences", m3.count()));
        // current -1 (caret outside chunks) falls back to the plain count forms. Line 4 sits in
        // the unchanged run between the two chunks (chunk spans are lines 0 and 9).
        assert_eq!(m3.counter_text(Some(4)), "2 differences");
        // A caret INSIDE chunk 0 (line 0 was the earlier mistake) reads "1 of 2".
        assert_eq!(m3.counter_text(Some(0)), "1 of 2 differences");
    }

    #[test]
    fn w6_counter_zero_cases() {
        let opts = DiffViewOptions::default();
        // identical (raw equality, DiffEditor.tsx:1024)
        let m = DiffModel::build("same\n", "same\n", opts);
        assert_eq!(m.counter_text(None), "Contents are identical");
        // eolOnly (1021-1022, 1144-1145): raw differs, normalized equal.
        let m = DiffModel::build("a\nb\n", "a\r\nb\r\n", opts);
        assert_eq!(m.counter_text(None), "Contents differ only in line separators");
        // whitespaceOnly under count==0 cannot co-occur (policy None keeps the change) — but
        // under the whitespace policy it shows the plain "No differences" first branch order:
        let mut o = DiffViewOptions::default();
        o.ignore = IgnorePolicy::Whitespace;
        let m = DiffModel::build("a  \nb\n", "a\nb\n", o);
        // equal keys -> no chunks; texts differ and strip-equal -> whitespaceOnly insight set,
        // but count==0 branch order is identical -> eol? no -> whitespace-only line.
        assert!(m.insights.whitespace_only);
        assert_eq!(m.counter_text(None), "Whitespace-only changes");
    }

    #[test]
    fn w6_whitespace_suffix_on_counter() {
        // ` · Whitespace-only changes` appends while chunks remain (DiffEditor.tsx:1154): the pair
        // must differ only in [ \\t] (stripSpaces equal, insights.whitespace_only).
        let m = DiffModel::build("one  \ntwo\nthree\n", "one\ntwo \nthree\n", DiffViewOptions::default());
        assert!(m.insights.whitespace_only);
        assert!(m.count() > 0);
        assert!(m.counter_text(None).ends_with(" · Whitespace-only changes"));
    }

    #[test]
    fn w6_ignore_policies_change_hunk_count() {
        // "Ignore whitespaces": leading-space-only changes must merge/vanish (comparison key).
        let old = "keep\n    indented\nkeep2\n";
        let new = "keep\nindented\nkeep2\n";
        let n = DiffViewOptions::default();
        let w = DiffViewOptions { ignore: IgnorePolicy::Whitespace, ..Default::default() };
        let t = DiffViewOptions { ignore: IgnorePolicy::Trim, ..Default::default() };
        assert_eq!(DiffModel::build(old, new, n).count(), 1);
        assert_eq!(DiffModel::build(old, new, w).count(), 0, "whitespace-insensitive: no difference");
        // Trim keeps interior differences but drops pure-indent ones.
        assert_eq!(DiffModel::build(old, new, t).count(), 0);
        // Interior whitespace still differs under trim.
        let a = "x y\n";
        let b = "x  y\n";
        assert_eq!(DiffModel::build(a, b, t).count(), 1);
        assert_eq!(DiffModel::build(a, b, w).count(), 0);
    }

    #[test]
    fn w6_whitespace_and_lines_trim_chunks() {
        // The 4th policy drops edge whitespace-only pairs from the chunk (processAdjoining trim).
        let old = "real\n   \nmid\n   \nend\n";
        let new = "real\n\t \nMID\n   \nend\n";
        let wl = DiffViewOptions { ignore: IgnorePolicy::WhitespaceAndLines, ..Default::default() };
        let w = DiffViewOptions { ignore: IgnorePolicy::Whitespace, ..Default::default() };
        let mw = DiffModel::build(old, new, w);
        let mwl = DiffModel::build(old, new, wl);
        // Under both policies the blank pairs are key-equal ("" == ""), so the middle word
        // change stands alone; trim must NOT lose the real change.
        assert_eq!(mwl.count(), 1);
        assert_eq!(mw.count(), 1);
        assert_eq!(mwl.chunks[0].lines.iter().filter(|l| l.kind != LineKind::Context).count(), 2);
    }

    #[test]
    fn w6_collapse_margin_min_size() {
        // Run of 5 unchanged between chunks: no widget (<6). Run of >=6: one widget, text N.
        let old: Vec<&str> = std::iter::once("A")
            .chain((1..=5).map(|i| if i == 3 { "x" } else { "k" }))
            .chain(std::iter::once("B"))
            .collect();
        let new: Vec<&str> = std::iter::once("A")
            .chain((1..=5).map(|i| if i == 3 { "y" } else { "k" }))
            .chain(std::iter::once("B"))
            .collect();
        let short = DiffModel::build(&text(&old), &text(&new), DiffViewOptions::default());
        assert_eq!(short.rows().iter().filter(|r| matches!(r, Row::GapRow { .. })).count(), 0, "5 unchanged lines stay expanded");
        let old2: Vec<&str> = std::iter::once("x")
            .chain(std::iter::repeat_n("k", 8))
            .chain(std::iter::once("y"))
            .collect();
        let new2: Vec<&str> = std::iter::once("X")
            .chain(std::iter::repeat_n("k", 8))
            .chain(std::iter::once("Y"))
            .collect();
        let m = DiffModel::build(&text(&old2), &text(&new2), DiffViewOptions::default());
        let rows = m.rows();
        let gaps: Vec<&Row> = rows.iter().filter(|r| matches!(r, Row::GapRow { .. })).collect();
        // The middle run between the two chunks is 8 lines (>=6): one widget, 8-6 hidden.
        assert_eq!(gaps.len(), 1);
        let g = &m.gaps[1];
        assert_eq!(g.len(), 8);
        assert_eq!(g.hidden(), 2);
        assert_eq!(m.gaps.iter().filter(|g| g.hidden() > 0).count(), 1);
        assert_eq!(g.label(), "2 unchanged lines");
        assert_eq!(g.expand_label(), "Show 2 more lines below");
    }

    #[test]
    fn w6_expand_step_reveals_20_and_label_counts_down() {
        let mut old: Vec<&str> = vec!["A"];
        let mut new: Vec<&str> = vec!["A"];
        for i in 0..40 {
            old.push(if i == 20 { "x" } else { "k" });
            new.push(if i == 20 { "y" } else { "k" });
        }
        old.push("B");
        new.push("B");
        let mut m = DiffModel::build(&text(&old), &text(&new), DiffViewOptions::default());
        // The gap before the chunk is 21 lines long: hidden = 21 - (3+3) = 15 after margins.
        let gi = m.gaps.iter().position(|g| g.hidden() > 0 && g.index == 0).expect("folding gap");
        let before = m.gaps[gi].hidden();
        assert_eq!(m.gaps[gi].label(), format!("{before} unchanged lines"));
        m.expand_gap(gi);
        let after = m.gaps[gi].hidden();
        assert!(after < before, "expanding must shrink the hidden count");
        assert_eq!(after, 0, "one 20-line step eats the whole 15-line remainder");
        if after == 0 {
            // fully revealed: no widget row anymore
            assert!(!m.rows().iter().any(|r| matches!(r, Row::GapRow { gap } if *gap == gi)));
        }
    }

    #[test]
    fn w6_word_ranges_and_unicode() {
        // Word-level inner fragments on paired lines (cm.ts diffWords semantics).
        let m = DiffModel::build("hello brave world\n", "hello bright world\n", DiffViewOptions::default());
        assert_eq!(m.count(), 1);
        let chunk = &m.chunks[0];
        let del = chunk.lines.iter().find(|l| l.kind == LineKind::Removed).unwrap();
        let add = chunk.lines.iter().find(|l| l.kind == LineKind::Added).unwrap();
        assert_eq!(del.ranges, vec![(6, 11)]); // "brave"
        assert_eq!(add.ranges, vec![(6, 12)]); // "bright"
        // highlight lines -> no inner fragments
        let o = DiffViewOptions { highlight: HighlightPolicy::Lines, ..Default::default() };
        let m2 = DiffModel::build("hello brave world\n", "hello bright world\n", o);
        assert!(m2.chunks[0].lines.iter().all(|l| l.ranges.is_empty()));
    }

    #[test]
    fn w6_word_punctuation_and_cjk() {
        let (ra, rb) = word_ranges("fn old() {", "fn new() {");
        assert_eq!(ra, vec![(3, 6)]); // "old("
        assert_eq!(rb, vec![(3, 6)]);
        // CJK splits per character (isContinuousScript ideographic branch, text.ts:31-39): only
        // the single changed ideograph is the inner fragment. 旧 is bytes [6,9), 新 the same slot.
        let (ra, rb) = word_ranges("中文旧文本", "中文新文本");
        assert_eq!(ra, vec![(6usize, 9)]);
        assert_eq!(rb, vec![(6usize, 9)]);
    }

    #[test]
    fn w6_step_no_wrap_boundary_hint() {
        // Navigation order = chunk order; past the end -> Boundary (two-press protocol).
        let old = text(&["1", "x", "3", "4", "5", "6", "7", "8", "9", "y"]);
        let new = text(&["1", "X", "3", "4", "5", "6", "7", "8", "9", "Y"]);
        let m = DiffModel::build(&old, &new, DiffViewOptions { collapse: false, ..Default::default() });
        assert!(m.count() >= 2);
        // from before the first chunk: forward -> first chunk, backward -> boundary
        match m.step(Some(0), 1) {
            Step::Chunk(0, _) => {}
            other => panic!("expected first chunk, got {other:?}"),
        }
        assert_eq!(m.step(Some(0), -1), Step::Boundary(-1));
        // past the last: forward boundary, hint text exact (DiffEditor.tsx:670).
        assert_eq!(m.step(Some(m.chunks.last().unwrap().to_b), 1), Step::Boundary(1));
        assert_eq!(Step::hint(1), "Press again to go to the next file");
        assert_eq!(Step::hint(-1), "Press again to go to the previous file");
        // backward from the end lands on the last chunk.
        let last = m.count() - 1;
        assert!(matches!(m.step(Some(usize::MAX), -1), Step::Chunk(i, _) if i == last));
    }

    #[test]
    fn w6_reveal_first_last() {
        let old = text(&["a", "b", "c", "d"]);
        let new = text(&["a", "B", "c", "D"]);
        let m = DiffModel::build(&old, &new, DiffViewOptions::default());
        assert_eq!(m.reveal(true).unwrap().1, 1);
        assert_eq!(m.reveal(false).unwrap().1, 3);
    }

    #[test]
    fn w6_split_layout_widths() {
        // 30px divider (behaviour 81), panes fill the rest equally.
        let (pane, lx, dx, rx) = split_layout(1030.0);
        assert_eq!((pane, lx, dx, rx), (500.0, 0.0, 500.0, 530.0));
        let (p2, ..) = split_layout(10.0);
        assert_eq!(p2, 0.0, "narrower than the divider clamps to 0");
    }

    #[test]
    fn w6_split_rows_pair_cells() {
        let old = text(&["keep", "gone"]);
        let new = text(&["keep", "added", "extra"]);
        let m = DiffModel::build(&old, &new, DiffViewOptions { collapse: false, ..Default::default() });
        let rows = m.rows_split();
        // removed line pairs with first added, second added has a Blank on the left.
        let ch_row: Vec<&SplitRow> = rows
            .iter()
            .filter(|r| !matches!(r.left, Cell::Blank) && !matches!(r.right, Cell::Blank))
            .filter(|r| matches!(r.left, Cell::Line(ref l) if l.kind == LineKind::Removed))
            .collect();
        assert_eq!(ch_row.len(), 1);
        assert!(rows.iter().any(|r| matches!(r.left, Cell::Blank) && matches!(r.right, Cell::Line(_))));
    }

    #[test]
    fn w6_title_format_and_side_labels() {
        // diffInput.ts:126-130 — `name (HEAD ↔ Your version)` for a working diff.
        let d = DiffData::working("E:/repo/src/a.rs", Some("modified"), None, None);
        assert_eq!(d.title(), "a.rs (HEAD ↔ Your version)");
        // staged / unstaged side labels (diffInput.ts:138-143)
        let st = DiffData::working("x/y.txt", None, None, Some("staged"));
        assert_eq!(st.title(), "y.txt (HEAD ↔ Index)");
        let un = DiffData::working("x/y.txt", None, None, Some("unstaged"));
        assert_eq!(un.title(), "y.txt (Index ↔ Your version)");
        // untracked / added: left label "(does not exist)"
        let ut = DiffData::working("x/new.txt", Some("untracked"), None, None);
        assert_eq!(ut.title(), "new.txt ((does not exist) ↔ Your version)");
        // deleted: right "(deleted)"
        let dl = DiffData::working("x/gone.txt", Some("deleted"), None, None);
        assert_eq!(dl.title(), "gone.txt (HEAD ↔ (deleted))");
        // renamed HEAD label
        let rn = DiffData::working("x/new.txt", Some("renamed"), Some("old.txt"), None);
        assert_eq!(rn.title(), "new.txt (HEAD (old.txt) ↔ Your version)");
        // explicit title wins; file-vs-file form
        let f = DiffData {
            path: "a/b.txt".into(),
            left: DiffSide::File { path: "c/d.txt".into(), label: None },
            right: DiffSide::Worktree { label: None },
            line: None,
            line_side: None,
            title: None,
            reveal: None,
            embedded: false,
            mode: None,
            chain: Vec::new(),
        };
        assert_eq!(f.title(), "d.txt ↔ b.txt");
    }

    #[test]
    fn w6_side_key_tab_key_and_text_hash_js_parity() {
        // diffInput.ts:66-79 + 105 + 82-86; JS reference values computed with node (evidence).
        assert_eq!(text_hash(""), "ztntfp");
        assert_eq!(text_hash("abc"), "7aigaz");
        assert_eq!(text_hash("hello world"), "1n91413");
        assert_eq!(text_hash("中文"), "mj2ca5");
        let d = DiffData::working("p/f.txt", Some("modified"), None, None);
        assert_eq!(d.key(), "diff:p/f.txt:rev:HEAD::wt");
        let s = DiffSide::Rev { rev: ":0".into(), path: None, label: Some("Index".into()) };
        assert_eq!(DiffData::side_key(&s), "rev::0:");
        assert!(DiffData::is_index(&s));
        assert!(!DiffData::is_worktree(&s));
    }

    #[test]
    fn w6_side_label_rev_forms() {
        // diffInput.ts:88-103
        assert_eq!(side_label(&DiffSide::Rev { rev: "HEAD".into(), path: None, label: None }), "HEAD");
        assert_eq!(side_label(&DiffSide::Rev { rev: ":0".into(), path: None, label: None }), "Staged (index)");
        assert_eq!(
            side_label(&DiffSide::Rev { rev: "0123456789012345678901234567890123456789".into(), path: None, label: None }),
            "01234567"
        );
        assert_eq!(side_label(&DiffSide::Rev { rev: "v1.0".into(), path: None, label: None }), "v1.0");
        assert_eq!(side_label(&DiffSide::Worktree { label: None }), "Your version");
    }

    #[test]
    fn w6_parse_unified_numbers_and_files() {
        // The facade feeds `vcs_diff_text` output through here when only a patch exists.
        let patch = concat!(
            "diff --git a/x.rs b/x.rs\n",
            "--- a/x.rs\n",
            "+++ b/x.rs\n",
            "@@ -1,4 +1,4 @@ fn main()\n",
            " one\n",
            "-two\n",
            "+TWO\n",
            " three\n",
            " four\n",
            "diff --git a/y.txt b/y.txt\n",
            "--- /dev/null\n",
            "+++ b/y.txt\n",
            "@@ -0,0 +1,2 @@\n",
            "+hello\n",
            "+world\n",
        );
        let files = parse_unified(patch);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].old_path.as_deref(), Some("x.rs"));
        assert_eq!(files[0].hunks[0].section, "fn main()");
        let l = &files[0].hunks[0].lines;
        assert_eq!(l[1].old, Some(2));
        assert_eq!(l[1].kind, LineKind::Removed);
        assert_eq!(l[2].new, Some(2));
        assert_eq!(l[2].kind, LineKind::Added);
        assert_eq!(files[1].old_path, None);
        assert_eq!(files[1].hunks[0].lines[1].new, Some(2));
    }

    #[test]
    fn w6_hunks_overlapping_matches_reference() {
        // hunks.ts:90-107, table cases from its semantics.
        let hunks = vec![
            HunkRef { start: 2, lines: 1, old_start: 2, old_lines: 1 },
            HunkRef { start: 5, lines: 0, old_start: 5, old_lines: 2 }, // deletion marks line 5
            HunkRef { start: 9, lines: 2, old_start: 7, old_lines: 2 },
        ];
        // chunk exactly over hunk 0
        assert_eq!(hunks_overlapping(&hunks, 2, 3, 2, 3), vec![0]);
        // zero-width chunk at the deletion marker point hits hunk 1 (s1==e1==s2==e2)
        assert_eq!(hunks_overlapping(&hunks, -1, -1, 5, 5), vec![1]);
        // chunk spanning between hunks picks both neighbours that overlap
        assert_eq!(hunks_overlapping(&hunks, -1, -1, 4, 10), vec![1, 2]);
        // far away -> none (Nothing to stage path, DiffEditor.tsx:794-797)
        assert!(hunks_overlapping(&hunks, -1, -1, 20, 21).is_empty());
    }

    #[test]
    fn w6_eol_helpers() {
        // detectLineEnding (diffInput.ts:224-239): lf wins ties, crLf beats cr.
        assert_eq!(detect_line_ending("a\nb\n"), "lf");
        assert_eq!(detect_line_ending("a\r\nb\r\n"), "crLf");
        assert_eq!(detect_line_ending("a\rb\r"), "cr");
        assert_eq!(detect_line_ending("a\nb\r\nc\r\nd"), "crLf");
        assert_eq!(detect_line_ending("abc"), "lf");
        // lineEndingBadge (241-258): the separators actually PRESENT, joined.
        assert_eq!(line_ending_badge("a\r\nb\r\n"), "CRLF");
        assert_eq!(line_ending_badge("a\nb\r\nc"), "LF / CRLF");
        assert_eq!(line_ending_badge("no breaks"), "LF");
        // liveSideText (246-248)
        assert_eq!(live_side_text("a\nb\n", "crLf"), "a\r\nb\r\n");
        assert!(eol_only("a\n", "a\r\n"));
        assert!(!eol_only("a\n", "a\n"));
    }

    #[test]
    fn w6_options_roundtrip_and_defaults() {
        // DEFAULT_DIFF_OPTIONS (diffOptions.ts:44-51) + parse fallback (59-70).
        let d = DiffViewOptions::default();
        assert_eq!((d.mode.as_str(), d.ignore.as_str(), d.highlight.as_str()), ("split", "none", "words"));
        assert!(d.collapse && d.sync_scroll && !d.align_changes);
        let junk = serde_json::json!({"mode": "unified", "ignore": "bogus", "collapse": "yes"});
        let p = DiffViewOptions::from_json(&junk);
        assert_eq!((p.mode.as_str(), p.ignore.as_str()), ("unified", "none"));
        assert!(p.collapse, "non-boolean falls back to the default true");
        let dir = std::env::temp_dir().join(format!("gitrune-w6-opts-{}", std::process::id()));
        let mut o = DiffViewOptions::default();
        o.highlight = HighlightPolicy::None;
        o.save(&dir).unwrap();
        assert_eq!(DiffViewOptions::load(&dir).highlight, HighlightPolicy::None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn w6_collapse_toggle_preserves_chunks() {
        // Ignore-whitespaces toggle changes the HUNK (chunk) count; collapse toggle does not.
        let old = "a\n x\nb\n";
        let new = "a\nx\nb\n";
        let mut m = DiffModel::build(old, new, DiffViewOptions::default());
        assert_eq!(m.count(), 1);
        m.set_collapse(false);
        assert_eq!(m.count(), 1);
        let rows_before = m.rows().len();
        m.set_collapse(true);
        assert_eq!(m.rows().len(), rows_before, "run is 0 lines; no widget either way");
        // policy switch rebuild
        m.opts.ignore = IgnorePolicy::Whitespace;
        let rebuilt = DiffModel::build(old, new, m.opts);
        assert_eq!(rebuilt.count(), 0);
        assert_eq!(rebuilt.counter_text(None), "Whitespace-only changes");
    }

    #[test]
    fn w6_word_expansion_over_between_whitespace() {
        // expandWhitespaces (text.ts:61-100): two word changes separated ONLY by a space merge
        // into one range. (All-alphanumeric runs are single chunks per getInlineChunks — "aXb"
        // would be ONE word, so the fixture uses true multi-word lines.)
        let (ra, rb) = word_ranges("x Y z", "p Q z");
        assert_eq!(ra, vec![(0, 3)]); // x + space + Y merged; z matched and stays out
        assert_eq!(rb, vec![(0, 3)]);
        // Punctuation between two changes does NOT merge (matchPunctuation is separate).
        let (na, _) = word_ranges("x, Y", "p, Q");
        assert_eq!(na, vec![(0, 1), (3, 4)]);
    }

    #[test]
    fn w6_gap_model_positions() {
        // Gaps: chunks.len()+1, half-open line runs per side, index order.
        let old = text(&["k1", "k2", "k3", "k4", "k5", "k6", "k7", "x"]);
        let new = text(&["k1", "k2", "k3", "k4", "k5", "k6", "k7", "y"]);
        let m = DiffModel::build(&old, &new, DiffViewOptions::default());
        assert_eq!(m.gaps.len(), 2);
        assert_eq!((m.gaps[0].old_from, m.gaps[0].old_to), (0, 7));
        // split_lf = CodeMirror split(/\r?\n/): the trailing \n leaves a 9th empty line, so the
        // after-region is (8, 9).
        assert_eq!((m.gaps[1].old_from, m.gaps[1].old_to), (8, 9));
        // 7 unchanged >= 6: folds, 7-6=1 hidden -> the singular label form (kit labels.rs:185).
        assert_eq!(m.gaps[0].label(), "1 unchanged line");
    }
}
