//! W7 (G9): Git Log tab — the biggest screen of the gap list (124 items) and the
//! home of ALL four V4 misses: #1 the relative-date column, #2 the real graph
//! (painted lanes from [`crate::loggraph`], never ●/│ glyphs), #3 the Paths filter
//! and #9 the refs badges. This module is the PURE model (filters, options,
//! timestamps, ref labels, selection, branch tree, persistence); the view lives in
//! `logview.rs`, the poll/dispatch glue in `app.rs` (W5/W6 file split discipline).
//!
//! Query assembly mirrors `logStore.ts:895-927` field-for-field
//! (`branches/authors/authorsExact/text(+regex/case)/paths/ranges/sinceMs/untilMs/
//! order/firstParent/noMerges/summaryOnly/limit=PAGE`) against `ide_vcs::LogQuery`
//! (fields audited in crates/ide-vcs/src/lib.rs:181-245 — MATCH, read-only).
//!
//! Persistence (declared deviations): options → `<recents>/git-log-options.json`
//! (reference localStorage key `openidea.vcs.logOptions`, logOptions.ts:86), bookmarks
//! → `<recents>/git-log-bookmarks.json` (reference: logStore.ts:213 session blob +
//! platform bookmarks keyed `git-log:{repo}#{id}` (logBookmarks.ts:5); the shell keeps
//! the raw id — single repo). Both under GITRUNE_RECENTS_DIR (lessons §4.13).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::loggraph::{self, GraphCommit, GraphRow};

/// GitLog.tsx:128-129 — 26px rows, 14px lanes.
pub const ROW: f32 = 26.0;
pub const LANE: f32 = 14.0;
/// logStore.ts:106 PAGE = 300 commits per request.
pub const PAGE: u32 = 300;
pub const DAY_MS: f64 = 86_400_000.0;

/// The Log filter state (`LogFilters`, logStore.ts:41-58; the Repository chip needs
/// >1 vcs root — the shell is single-root, so `repositories` is structurally absent,
/// NOTE).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LogFilters {
    /// Selected starting refs (Branch chip). Empty = all branches.
    pub branches: Vec<String>,
    /// Author needles (User chip); "ME" resolves to the git user (logStore.ts:139-142).
    pub authors: Vec<String>,
    pub text: String,
    pub regex: bool,
    pub match_case: bool,
    /// File-history scope (per-file History tabs — W17 consumers still route here).
    pub path: Option<String>,
    /// The Paths filter (V4 miss #3): repository-relative paths (logStore f.paths).
    pub paths: Vec<String>,
    /// A revision range typed via Select… (`@{u}..HEAD` style; ranges field).
    pub range: Option<String>,
    pub date: Option<LogDate>,
}

/// The Date chip value: presets carry their label, custom ranges format via
/// `dateRangeLabel` (logStore.ts:151-161, `before` exclusive).
#[derive(Clone, Debug, PartialEq)]
pub struct LogDate {
    pub label: String,
    /// Inclusive lower bound (epoch ms) → `since_ms`.
    pub after: Option<f64>,
    /// Exclusive upper bound (epoch ms) → `until_ms`.
    pub before: Option<f64>,
}

/// Presets, verbatim (GitLog.tsx:652-657).
pub const DATE_OPTIONS: [(&str, f64); 4] =
    [("Last 24 Hours", 1.0), ("Last 7 Days", 7.0), ("Last 30 Days", 30.0), ("Last Year", 365.0)];

/// `dateRangeLabel` (logStore.ts:151-161): both bounds "YYYY-MM-DD – YYYY-MM-DD"
/// (end = To minus 1 day), after-only "after YYYY-MM-DD", before-only "until …".
/// The reference's `day()` reads LOCAL calendar fields (`getFullYear` etc.), so
/// hotfix 10 shifts the boundary instants into the local frame too (the custom
/// "Select…" range chips are built from the local wall clock).
pub fn date_range_label(after: Option<f64>, before: Option<f64>) -> String {
    date_range_label_at(after, before, local_offset_secs())
}

/// Offset-injected core (offset 0 = the UTC frame the w7 fixtures pin).
pub fn date_range_label_at(after: Option<f64>, before: Option<f64>, offset_secs: i64) -> String {
    match (after, before) {
        (Some(a), Some(b)) => format!("{} – {}", iso_day_at(a, offset_secs), iso_day_at(b - DAY_MS, offset_secs)),
        (Some(a), None) => format!("after {}", iso_day_at(a, offset_secs)),
        (None, Some(b)) => format!("until {}", iso_day_at(b - DAY_MS, offset_secs)),
        (None, None) => String::new(),
    }
}

fn iso_day_at(ms: f64, offset_secs: i64) -> String {
    let (y, m, d) = civil_from_days(((ms + offset_secs as f64 * 1000.0) / DAY_MS).floor() as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    // Howard Hinnant days→civil (same algorithm model.rs uses for the clock widget).
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `LogOptions` (logOptions.ts:11-47) — the fields the shell implements; the rest of
/// the reference's option keys (columnOrder/columnWidths/diffLocation…) round-trip
/// untouched inside the JSON blob so a later slice keeps them. Defaults = IDEA parity
/// (logOptions.ts:50-81).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogOptions {
    /// "date" | "topo" | "standard".
    pub sort: &'static str,
    pub first_parent: bool,
    pub no_merges: bool,
    pub collapse_linear: bool,
    pub compact_refs: bool,
    pub tag_names: bool,
    pub long_edges: bool,
    pub commit_timestamp: bool,
    pub refs_on_left: bool,
    pub show_author: bool,
    pub show_date: bool,
    pub show_hash: bool,
    pub highlight_mine: bool,
    pub highlight_merges: bool,
    pub highlight_current_branch: bool,
    pub show_branches: bool,
    pub group_by_directory: bool,
    pub show_details: bool,
    /// LogSettingsPage.tsx:14 showLineStats ("Show lines added and deleted").
    pub show_line_stats: bool,
    /// LogSettingsPage.tsx:21 showGitHubChecks ("GitHub Commit Checks" column).
    pub github_checks: bool,
}

impl Default for LogOptions {
    fn default() -> Self {
        Self {
            sort: "date",
            first_parent: false,
            no_merges: false,
            collapse_linear: false,
            compact_refs: true,
            tag_names: false,
            long_edges: false,
            commit_timestamp: false,
            refs_on_left: false,
            show_author: true,
            show_date: true,
            show_hash: false,
            highlight_mine: true,
            highlight_merges: true,
            highlight_current_branch: true,
            show_branches: true,
            group_by_directory: true,
            show_details: true,
            show_line_stats: false,
            github_checks: false,
        }
    }
}

impl LogOptions {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "sort": self.sort,
            "firstParent": self.first_parent,
            "noMerges": self.no_merges,
            "collapseLinear": self.collapse_linear,
            "compactRefs": self.compact_refs,
            "tagNames": self.tag_names,
            "longEdges": self.long_edges,
            "commitTimestamp": self.commit_timestamp,
            "refsOnLeft": self.refs_on_left,
            "showAuthor": self.show_author,
            "showDate": self.show_date,
            "showHash": self.show_hash,
            "highlightMine": self.highlight_mine,
            "highlightMerges": self.highlight_merges,
            "highlightCurrentBranch": self.highlight_current_branch,
            "showBranches": self.show_branches,
            "groupByDirectory": self.group_by_directory,
            "showDetails": self.show_details,
            "showLineStats": self.show_line_stats,
            "githubChecks": self.github_checks,
        })
    }

    /// `parseLogOptions` validation (logOptions.ts:88-110): enums whitelisted,
    /// booleans only, everything else keeps its default.
    pub fn from_json(v: &serde_json::Value) -> Self {
        let mut o = Self::default();
        if let Some(s) = v.get("sort").and_then(|s| s.as_str()) {
            o.sort = match s {
                "standard" | "topo" | "date" => {
                    if s == "standard" {
                        "standard"
                    } else if s == "topo" {
                        "topo"
                    } else {
                        "date"
                    }
                }
                _ => o.sort,
            };
        }
        let b = |key: &str, slot: &mut bool| {
            if let Some(x) = v.get(key).and_then(|x| x.as_bool()) {
                *slot = x;
            }
        };
        b("firstParent", &mut o.first_parent);
        b("noMerges", &mut o.no_merges);
        b("collapseLinear", &mut o.collapse_linear);
        b("compactRefs", &mut o.compact_refs);
        b("tagNames", &mut o.tag_names);
        b("longEdges", &mut o.long_edges);
        b("commitTimestamp", &mut o.commit_timestamp);
        b("refsOnLeft", &mut o.refs_on_left);
        b("showAuthor", &mut o.show_author);
        b("showDate", &mut o.show_date);
        b("showHash", &mut o.show_hash);
        b("highlightMine", &mut o.highlight_mine);
        b("highlightMerges", &mut o.highlight_merges);
        b("highlightCurrentBranch", &mut o.highlight_current_branch);
        b("showBranches", &mut o.show_branches);
        b("groupByDirectory", &mut o.group_by_directory);
        b("showDetails", &mut o.show_details);
        b("showLineStats", &mut o.show_line_stats);
        b("githubChecks", &mut o.github_checks);
        o
    }
}

/// Options that change WHICH commits the backend returns (logOptions.ts:84): only
/// sort / firstParent / noMerges reload the log.
pub fn query_option_changed(before: &LogOptions, after: &LogOptions) -> bool {
    before.sort != after.sort || before.first_parent != after.first_parent || before.no_merges != after.no_merges
}

/// The Log tab's full state: filters/options + the loaded page + selection + every
/// popup's MenuState (kit lesson: one state per menu — two menus bound to one state
/// fight over outside-press dismissal) + the background-job inboxes (the W5/W6
/// thread pattern; the paint never touches the engine).
pub struct Panel {
    pub filters: LogFilters,
    pub opts: LogOptions,
    /// The loaded page (newest first).
    pub commits: Vec<ide_vcs::Commit>,
    pub loading: bool,
    pub error: Option<String>,
    /// Laid-out graph rows, parallel to the last `graph_for_len` commits.
    pub graph: Vec<GraphRow>,
    pub graph_for_len: u64,
    /// Selected commit ids (the reference keys `{repo}\0{hash}`; single repo keeps the
    /// raw id — the split-last-\0 bookmark lookup still resolves, NOTE shape).
    pub selected: Vec<String>,
    pub lead: Option<String>,
    pub anchor: Option<String>,
    /// Keyboard cursor row (aria-activedescendant target).
    pub cursor: usize,
    /// Selected commit's details + changed files + line stats (id-keyed cache).
    pub details: Option<(String, ide_vcs::LogDetails)>,
    pub files: Option<(String, Vec<ide_vcs::ChangedFile>)>,
    pub file_stats: Vec<ide_vcs::FileLineStats>,
    pub file_sel: Option<String>,
    /// Starred commits: key → summary (the Bookmarked Commits menu labels).
    pub bookmarks: HashMap<String, String>,
    // ---- popups / dialogs ----
    pub commit_menu: rune_kit::MenuState,
    pub branch_menu: rune_kit::MenuState,
    pub file_menu: rune_kit::MenuState,
    pub graph_menu: rune_kit::MenuState,
    pub view_menu: rune_kit::MenuState,
    pub bookmark_menu: rune_kit::MenuState,
    pub user_menu: rune_kit::MenuState,
    pub date_menu: rune_kit::MenuState,
    pub paths_menu: rune_kit::MenuState,
    pub recent_menu: rune_kit::MenuState,
    pub branch_popup: rune_kit::MenuState,
    /// Window-point anchor for the pointer-anchored menus (the W2 pattern: menus that
    /// follow a right-click need `.at(x,y)`, an offscreen trigger never renders).
    pub menu_at: Option<(f32, f32)>,
    pub branch_menu_row: Option<String>,
    pub goto_open: bool,
    pub paths_open: bool,
    pub goto_edit: rune::TextEdit,
    pub goto_error: Option<String>,
    pub tag_open: bool,
    pub tag_edit: rune::TextEdit,
    pub tag_commit: Option<String>,
    pub rename_branch: Option<String>,
    pub rename_edit: rune::TextEdit,
    pub new_branch_start: Option<String>,
    // ---- mirrored input fields ----
    pub branch_field: rune::TextEdit,
    pub text_field: rune::TextEdit,
    pub popup_field: rune::TextEdit,
    /// Branches-pane selection keys + the keyboard lead node.
    pub branch_selected: Vec<String>,
    pub branch_lead: Option<String>,
    /// Recent filter sets (the reference's recentFilterValues; cap 10) and path sets.
    pub recents: Vec<LogFilters>,
    pub path_recents: Vec<Vec<String>>,
    /// Paths-dialog candidates cached from the loaded pages (union of changed paths).
    pub path_options: Vec<String>,
    /// The "Load Newer Commits" one-shot.
    pub load_newer: bool,
    /// The moment the text filter first differed (the poll's 300ms debounce anchor; 0 =
    /// no pending edit).
    pub pending_since: f64,
    /// The clock rows were formatted against (the poll bumps it per minute so
    /// "5 min ago" buckets flip without user action).
    pub now_ms: f64,
    /// Engine round-trip counters: `rev` = a query change was requested,
    /// `loaded_rev` = the page answering `rev` landed; `tab_rev` bumps view-only state.
    pub rev: u64,
    pub loaded_rev: u64,
    pub tab_rev: u64,
    /// True once the first page landed this process (boot spawns even at rev==0).
    pub loaded: bool,
    /// Hotfix-16 #6 (STATE row #6): true while focus is on the commit list or inside it — the
    /// kit `El::on_focus_within_change` mirror of CSS `.list:focus-within` (GitLog.module.css:247-248).
    /// Selected rows ride --bg-tree-selected while it holds, --bg-tree-selected-inactive otherwise.
    pub list_focus_within: bool,
    /// Hotfix-19 #7: focus-within of the branches `<Tree>` host (`log-branches`) —
    /// Tree.module.css:76-78 lane (the ref renders a focusable Tree there, GitLog.tsx:545).
    pub branch_focus_within: bool,
    /// Hotfix-19 #7: focus-within of the changed-files host (`log-files`) — same `<Tree>` family
    /// (GitLog.tsx:2681); the shell's host carries role=tree already.
    pub file_focus_within: bool,
    /// commit id → decoration names (vcs_log_refs inverted).
    pub refs_map: HashMap<String, Vec<String>>,
    /// `user.email` else `user.name` (logStore.ts:166-173) — "me" + My Commits.
    pub me: Option<String>,
    pub users: Vec<String>,
    pub branches: Vec<ide_vcs::Branch>,
    pub tags: Vec<String>,
    pub head: Option<String>,
    pub head_commit: Option<String>,
    // ---- job inboxes ----
    pub page_inbox: std::sync::Arc<std::sync::Mutex<Option<PageResult>>>,
    pub details_inbox: std::sync::Arc<std::sync::Mutex<Option<(String, Result<DetailsResult, String>)>>>,
    pub seek_inbox: std::sync::Arc<std::sync::Mutex<Option<(String, Result<Option<Vec<ide_vcs::Commit>>, String>)>>>,
    /// The revision expression Go to Hash/Branch/Tag is chasing (dialog + seek).
    pub seek_pending: Option<String>,
    /// `rev` at the moment a seek spawned (the answer must not be clobbered by a newer page).
    pub seek_rev: u64,
}

/// What one page load carries back (all reads from the same Engine snapshot).
pub struct PageResult {
    pub rev: u64,
    pub commits: Result<Vec<ide_vcs::Commit>, String>,
    pub refs: Option<std::collections::BTreeMap<String, String>>,
    pub users: Vec<String>,
    pub branches: Vec<ide_vcs::Branch>,
    pub tags: Vec<String>,
    pub branch_info: Option<ide_vcs::BranchInfo>,
    pub me: Option<String>,
}

/// What one details load carries back for a revision.
pub struct DetailsResult {
    pub details: ide_vcs::LogDetails,
    pub files: Vec<ide_vcs::ChangedFile>,
    pub stats: Vec<ide_vcs::FileLineStats>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            filters: LogFilters::default(),
            opts: LogOptions::default(),
            commits: Vec::new(),
            loading: false,
            error: None,
            graph: Vec::new(),
            graph_for_len: 0,
            selected: Vec::new(),
            lead: None,
            anchor: None,
            cursor: 0,
            details: None,
            files: None,
            file_stats: Vec::new(),
            file_sel: None,
            bookmarks: HashMap::new(),
            commit_menu: rune_kit::MenuState::new(),
            branch_menu: rune_kit::MenuState::new(),
            file_menu: rune_kit::MenuState::new(),
            graph_menu: rune_kit::MenuState::new(),
            view_menu: rune_kit::MenuState::new(),
            bookmark_menu: rune_kit::MenuState::new(),
            user_menu: rune_kit::MenuState::new(),
            date_menu: rune_kit::MenuState::new(),
            paths_menu: rune_kit::MenuState::new(),
            recent_menu: rune_kit::MenuState::new(),
            branch_popup: rune_kit::MenuState::new(),
            menu_at: None,
            branch_menu_row: None,
            goto_open: false,
            paths_open: false,
            goto_edit: rune::TextEdit::default(),
            goto_error: None,
            tag_open: false,
            tag_edit: rune::TextEdit::default(),
            tag_commit: None,
            rename_branch: None,
            rename_edit: rune::TextEdit::default(),
            new_branch_start: None,
            branch_field: rune::TextEdit::default(),
            text_field: rune::TextEdit::default(),
            popup_field: rune::TextEdit::default(),
            branch_selected: Vec::new(),
            branch_lead: None,
            recents: Vec::new(),
            path_recents: Vec::new(),
            path_options: Vec::new(),
            load_newer: false,
            pending_since: 0.0,
            now_ms: 0.0,
            rev: 0,
            loaded_rev: 0,
            tab_rev: 0,
            loaded: false,
            list_focus_within: false,
            branch_focus_within: false,
            file_focus_within: false,
            refs_map: HashMap::new(),
            me: None,
            users: Vec::new(),
            branches: Vec::new(),
            tags: Vec::new(),
            head: None,
            head_commit: None,
            page_inbox: std::sync::Arc::new(std::sync::Mutex::new(None)),
            details_inbox: std::sync::Arc::new(std::sync::Mutex::new(None)),
            seek_inbox: std::sync::Arc::new(std::sync::Mutex::new(None)),
            seek_pending: None,
            seek_rev: 0,
        }
    }
}

impl Panel {
    /// The bookmark key (logStore.ts bookmarks map; reference `${repo}\0${hash}`).
    pub fn bookmark_key(id: &str) -> String {
        id.to_string()
    }
}

/// Keep-set for Collapse Linear Branches (GitLog.tsx:1325-1338): HEAD + selection +
/// bookmarks + the cursor row.
pub fn keep_set(p: &Panel) -> HashSet<String> {
    let mut keep: HashSet<String> = p.selected.iter().cloned().collect();
    if let Some(h) = &p.head_commit {
        keep.insert(h.clone());
    }
    if let Some(c) = p.commits.get(p.cursor) {
        keep.insert(c.id.clone());
    }
    keep
}

/// Re-lays the loaded page out after a presentation-option change.
pub fn relayout(p: &mut Panel) {
    let keep = keep_set(p);
    p.graph = layout_graph(&p.commits, &p.opts, &keep);
    p.graph_for_len = p.rev;
}

/// Any filter set besides none (logStore.ts:125-136).
pub fn has_filters(f: &LogFilters) -> bool {
    !f.branches.is_empty()
        || !f.authors.is_empty()
        || !f.text.is_empty()
        || f.path.is_some()
        || !f.paths.is_empty()
        || f.range.is_some()
        || f.date.is_some()
}

/// `resolveAuthors` (logStore.ts:139-142): ME → the user value, blanks/dupes dropped.
pub fn resolve_authors(authors: &[String], me: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in authors {
        let v = if a == "ME" { me.unwrap_or("") } else { a.as_str() }.trim().to_string();
        if !v.is_empty() && !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// The first-page row cap of a file/folder History (`vcs.limitHistory` gate, logStore.ts:812
/// `cap` + :849 `limit = Math.min(PAGE, cap - loaded)`, loaded = 0 on every replace reload —
/// the shell has no append-pages lane yet, so the `- loaded` term is structurally absent,
/// NOTE). Unscoped logs (repository view: no `path`/`paths`) are NEVER capped — that is the
/// reference's exact `(f.path || f.paths?.length) && vcs.limitHistory` condition. A stored 0
/// would mean "no limit" to the engine (lib.rs:866) while the reference's validator floor is 10
/// (workflowSettings.ts:158), so the cap clamps up to 1 — the panel still shows rows.
pub fn page_cap(filters: &LogFilters, page: u32, vcs: &ide_core::settings::VcsSettings) -> u32 {
    let scoped = filters.path.is_some() || !filters.paths.is_empty();
    if scoped && vcs.limit_history {
        page.min(vcs.history_limit.max(1))
    } else {
        page
    }
}

/// The `vcs_log` page query the panel runs (logStore.ts:895-927, single repo).
/// Hotfix-8 WIRE-NOW: `vcs.limitHistory` + `vcs.historyLimit` cap the FIRST page of a
/// PATH-SCOPED log exactly like loadPage (see `page_cap`); the caller passes the render
/// snapshot's `vcs` block.
pub fn build_query(
    filters: &LogFilters,
    opts: &LogOptions,
    me: Option<&str>,
    vcs: &ide_core::settings::VcsSettings,
) -> ide_vcs::LogQuery {
    let order = match opts.sort {
        "date" => ide_vcs::LogOrder::Date,
        "standard" => ide_vcs::LogOrder::Standard,
        _ => ide_vcs::LogOrder::Topo,
    };
    ide_vcs::LogQuery {
        branch: None,
        branches: filters.branches.clone(),
        authors: resolve_authors(&filters.authors, me),
        authors_exact: true,
        path: filters.path.as_ref().map(|s| PathBuf::from(s).into()),
        paths: filters.paths.iter().map(|s| PathBuf::from(s).into()).collect(),
        follow: false,
        author: None,
        text: {
            let t = filters.text.trim();
            (!t.is_empty()).then(|| t.to_string())
        },
        text_regex: filters.regex,
        text_match_case: filters.match_case,
        range: None,
        ranges: filters.range.iter().flat_map(|s| s.split_whitespace().map(str::to_string)).collect(),
        request: None,
        summary_only: true,
        stop_at: None,
        retain_until: None,
        skip: 0,
        seek: None,
        limit: page_cap(filters, PAGE, vcs),
        order,
        first_parent: opts.first_parent,
        no_merges: opts.no_merges,
        since_ms: filters.date.as_ref().and_then(|d| d.after),
        until_ms: filters.date.as_ref().and_then(|d| d.before),
        speed_search: None,
        search_fields: Vec::new(),
    }
}

/// The graph input for one page (G9 behaviors: edges computed client-side from
/// parents in children-before-parents order; `graph_parents` carry the FILTERED
/// adjacency when set — never the revision parents — and `graph_boundary_parents`
/// render as shallow arrows; ide-vcs Commit fields audited lib.rs:112-152 — MATCH).
pub fn graph_commits(commits: &[ide_vcs::Commit]) -> Vec<GraphCommit> {
    commits
        .iter()
        .map(|c| {
            let parents = c.graph_parents.clone().unwrap_or_else(|| c.parents.clone());
            let dashed = if c.graph_dashed.len() == parents.len() {
                c.graph_dashed.clone()
            } else if c.dashed.len() == parents.len() {
                c.dashed.clone()
            } else {
                vec![false; parents.len()]
            };
            let boundary: HashSet<&str> = c.graph_boundary_parents.iter().map(String::as_str).collect();
            let edge_types = parents
                .iter()
                .map(|p| {
                    if boundary.contains(p.as_str()) { loggraph::EdgeKind::Shallow } else { loggraph::EdgeKind::Normal }
                })
                .collect();
            GraphCommit {
                id: c.id.clone(),
                parents,
                dashed,
                refs: c.refs.clone(),
                remote_names: Vec::new(),
                edge_types,
            }
        })
        .collect()
}

/// Lay the page out: optional Collapse-Linear on top of the raw graph input
/// (keep-set = HEAD + selection + bookmarks, GitLog.tsx:1325-1338), then the
/// loggraph pipeline (long-edge elision + compaction + straightening).
pub fn layout_graph(commits: &[ide_vcs::Commit], opts: &LogOptions, keep: &HashSet<String>) -> Vec<GraphRow> {
    let source = graph_commits(commits);
    let graph: Vec<GraphCommit> =
        if opts.collapse_linear { loggraph::collapse_linear(&source, keep, None).1 } else { source };
    let (laid, _state) = loggraph::compute_graph(&graph, loggraph::empty_graph_state());
    let laid = if opts.long_edges { laid } else { loggraph::hide_long_edges(&laid, 30) };
    loggraph::straighten_lane_changes(&loggraph::compact_lanes(&laid))
}

/// Hotfix 10 (journey-rel follow-up): the system's local UTC offset in SECONDS,
/// resolved once per process. The reference buckets Today/Yesterday by LOCAL day and
/// renders a local HH:mm (dateFormat.ts:78-91 `toDateString()` + `getHours()`); the
/// shell pre-fix bucketed UTC days and printed a UTC clock (a 19:44-local commit read
/// "Today 11:44" on this UTC+8 box) while the W8 status clock hardcoded +08:00
/// (app.rs) — each half-wrong.
///
/// Dependency decision: no new crate. A raw `extern "system" GetTimeZoneInformation`
/// block was written first but is impossible here — `src/lib.rs:18` carries
/// `#![forbid(unsafe_code)]` (not in this hotfix's file set), and the `windows` crate
/// family in the lock reaches us only through rune-win32, too heavy for one call.
/// Instead the already-linked engine facade exposes `rune::LocalTime`
/// (rune-core/src/time/local.rs): plain-Rust calendar math over the OS zone,
/// `GetDynamicTimeZoneInformation` + `SystemTimeToTzSpecificLocalTimeEx` on Windows
/// (safe, per-instant DST), `localtime_r` on Unix. So the shell uses the SAME syscall
/// surface the toolkit paints frames with.
///
/// Resolution order: `GITRUNE_TZ_OFFSET` (seconds east of UTC; harness hook, same
/// lineage as GITRUNE_RECENTS_DIR) → `rune::LocalTime::at(now).offset` → 0 (UTC, NOTE)
/// if the OS has no answer. NO hardcoded zone fallback.
/// NOTE (declared): the offset is a FIRST-USE snapshot (OnceLock, i.e. boot) applied to
/// every instant; DST rule changes made while the app runs, and per-commit historical
/// DST for commits within an hour of a local midnight on a transition day, are not
/// re-resolved. Fixed-offset zones (this box: Asia/Shanghai, +08:00 year-round) agree
/// with the reference exactly.
pub fn local_offset_secs() -> i64 {
    static CACHE: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        if let Ok(v) = std::env::var("GITRUNE_TZ_OFFSET")
            && let Ok(secs) = v.trim().parse::<i64>()
            && (-14 * 3600..=14 * 3600).contains(&secs)
        {
            return secs;
        }
        rune::LocalTime::at(crate::stash::now_ms()).offset as i64
    })
}

/// `formatTimestamp` pretty mode (dateFormat.ts:78-91):
/// <1min "Moments ago"; <60min "{N} min ago"; same LOCAL day "Today HH:mm"; previous
/// LOCAL day "Yesterday HH:mm"; older = formatDay "dd.MM.yyyy" (the default pattern).
/// Hotfix 10: day buckets AND the clock run on local wall time (epoch + offset), the
/// reference frame — the delta lanes are offset-invariant so they stay untouched.
pub fn format_timestamp(ms: f64, now_ms: f64) -> String {
    format_timestamp_at(ms, now_ms, local_offset_secs())
}

/// Offset-injected core (tests pass fixed zones; offset 0 = the pre-hotfix UTC frame
/// the w7 evidence fixtures pin).
pub fn format_timestamp_at(ms: f64, now_ms: f64, offset_secs: i64) -> String {
    let diff = now_ms - ms;
    if diff >= 0.0 && diff < 60_000.0 {
        return "Moments ago".into();
    }
    if diff >= 0.0 && diff < 60.0 * 60_000.0 {
        return format!("{} min ago", (diff / 60_000.0).floor() as i64);
    }
    let off = offset_secs as f64 * 1000.0;
    let day = |x: f64| ((x + off) / DAY_MS).floor() as i64;
    if day(ms) == day(now_ms) {
        return format!("Today {}", clock_at(ms, offset_secs));
    }
    if day(ms) == day(now_ms - DAY_MS) {
        return format!("Yesterday {}", clock_at(ms, offset_secs));
    }
    let (y, m, d) = civil_from_days(day(ms));
    format!("{d:02}.{m:02}.{y:04}")
}

/// 24-hour HH:mm on the machine's local wall clock (dateFormat.ts:62-67 — the product
/// Intl clock renders local "HH:mm"; hotfix 10 replaced the old fixed-UTC frame, which
/// only agreed with the reference while the evidence repos pinned UTC commit dates).
pub fn clock_of(ms: f64) -> String {
    clock_at(ms, local_offset_secs())
}

/// HH:mm at a fixed `offset_secs` east of UTC (pure; the injection seam for tests).
/// hf11 NOTE: the hour half uses `div_euclid` — the old `/` truncated, so an instant in
/// (-1 h, 0) at its frame (pre-epoch times under offset 0) printed `00:MM` for `23:MM`.
/// All ms >= 0 lanes are byte-identical; found by menu.rs's new negative-epoch seam case.
pub fn clock_at(ms: f64, offset_secs: i64) -> String {
    let mins = ((ms + offset_secs as f64 * 1000.0) / 60_000.0).floor() as i64;
    format!("{:02}:{:02}", mins.div_euclid(60).rem_euclid(24), mins.rem_euclid(60))
}

/// Epoch ms shifted into the local day-bucket frame (cached offset).
pub fn to_local_ms(ms: f64) -> f64 {
    ms + local_offset_secs() as f64 * 1000.0
}

/// Hotfix 11 (shared seam, lead-authorized minimal log.rs addition): the LOCAL calendar
/// day index at a fixed `offset_secs` — floor((ms + offset) / DAY_MS). This is the ONE
/// day-boundary helper the leftover absolute-date renderers use instead of their own
/// `/ 86_400_000` UTC math: the reference buckets calendar days by LOCAL fields
/// (`github/ui/prettyDate.ts:19-27` `getFullYear()`, welcome `RecentList.tsx:176`
/// `toLocaleDateString()` — both local). Elapsed-duration lanes are untouched (offset-
/// invariant), which is why this is days-only. Pure; the callers' `_at` seams pass it.
pub fn local_day_at(ms: f64, offset_secs: i64) -> i64 {
    ((ms + offset_secs as f64 * 1000.0) / DAY_MS).floor() as i64
}

/// One reference badge (logOptions.ts:137-182 RefLabel).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefLabel {
    pub kind: RefKind,
    /// Empty for a tag shown without its name (tagNames off).
    pub text: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    Head,
    Local,
    Remote,
    Tag,
}

/// `refLabels` port (logOptions.ts:152-182): HEAD is emitted only when compact is off
/// or it is the only ref; a local branch absorbs its remote-tracking branches
/// (`origin & main`); without tag names the tags collapse into one icon-only badge.
pub fn ref_labels(refs: &[String], compact: bool, tag_names: bool, remote_names: &HashSet<String>) -> Vec<RefLabel> {
    let is_remote = |r: &str| {
        if !remote_names.is_empty() { remote_names.contains(r) } else { r.contains('/') }
    };
    let tags: Vec<&str> = refs.iter().filter_map(|r| r.strip_prefix("tag: ")).collect();
    let branches: Vec<&str> =
        refs.iter().filter(|r| *r != "HEAD" && !r.starts_with("tag: ")).map(String::as_str).collect();
    let mut out: Vec<RefLabel> = Vec::new();
    if refs.iter().any(|r| r == "HEAD") && (!compact || branches.is_empty()) {
        out.push(RefLabel { kind: RefKind::Head, text: "HEAD".into(), title: "HEAD".into() });
    }
    let locals: Vec<&str> = branches.iter().filter(|b| !is_remote(b)).copied().collect();
    let remotes: Vec<&str> = branches.iter().filter(|b| is_remote(b)).copied().collect();
    let mut absorbed: HashSet<String> = HashSet::new();
    for l in locals {
        let tracking: Vec<String> = if compact {
            remotes.iter().filter(|r| r.ends_with(&format!("/{l}"))).map(|r| r.to_string()).collect()
        } else {
            Vec::new()
        };
        for t in &tracking {
            absorbed.insert(t.clone());
        }
        let prefixes: Vec<String> = tracking.iter().map(|r| r[..r.len() - l.len() - 1].to_string()).collect();
        out.push(RefLabel {
            kind: RefKind::Local,
            text: if prefixes.is_empty() { l.to_string() } else { format!("{} & {l}", prefixes.join(", ")) },
            title: std::iter::once(l.to_string()).chain(tracking).collect::<Vec<_>>().join(", "),
        });
    }
    for r in remotes {
        if !absorbed.contains(r) {
            out.push(RefLabel { kind: RefKind::Remote, text: r.to_string(), title: r.to_string() });
        }
    }
    if !tags.is_empty() {
        if tag_names {
            out.extend(tags.iter().map(|t| RefLabel { kind: RefKind::Tag, text: t.to_string(), title: t.to_string() }));
        } else {
            out.push(RefLabel { kind: RefKind::Tag, text: String::new(), title: tags.join(", ") });
        }
    }
    out
}

/// `pick` selection model (GitLog.tsx:1447-1454 + logStore.ts:1047-1080): click =
/// select only; Shift = contiguous range over the VISIBLE rows keeping the anchor
/// first; Ctrl/Cmd toggles.
pub fn pick(
    ids: &[String],
    sel: &mut Vec<String>,
    anchor: &mut Option<String>,
    lead: &mut Option<String>,
    id: &str,
    shift: bool,
    ctrl: bool,
) {
    if shift {
        let a = anchor.clone().and_then(|a| ids.iter().position(|x| x == &a));
        let i = ids.iter().position(|x| x == id);
        if let (Some(a), Some(i)) = (a, i) {
            let (lo, hi) = if a <= i { (a, i) } else { (i, a) };
            *sel = ids[lo..=hi].to_vec();
            *lead = Some(id.to_string());
            return;
        }
    }
    if shift || ctrl {
        if ctrl {
            match sel.iter().position(|x| x == id) {
                Some(p) => {
                    sel.remove(p);
                }
                None => sel.push(id.to_string()),
            }
        } else {
            *sel = vec![id.to_string()];
        }
        *lead = Some(id.to_string());
        if !ctrl {
            *anchor = Some(id.to_string());
        }
        return;
    }
    *sel = vec![id.to_string()];
    *anchor = Some(id.to_string());
    *lead = Some(id.to_string());
}

/// Keyboard ±n (GitLog.tsx:1528-1548): rows move by 1 or Page (20); Shift extends the
/// selection from the anchor (the anchor stays the range's first element).
pub fn key_move(
    ids: &[String],
    cursor: &mut usize,
    sel: &mut Vec<String>,
    anchor: &mut Option<String>,
    lead: &mut Option<String>,
    delta: i64,
    extend: bool,
    page: bool,
) {
    if ids.is_empty() {
        return;
    }
    let step = if page { 20 } else { 1 };
    *cursor = (*cursor as i64 + delta * step).clamp(0, ids.len() as i64 - 1) as usize;
    let at = ids[*cursor].clone();
    if extend {
        let a = anchor.clone().unwrap_or_else(|| at.clone());
        *anchor = Some(a.clone());
        let ai = ids.iter().position(|x| x == &a).unwrap_or(*cursor);
        let (lo, hi) = if ai <= *cursor { (ai, *cursor) } else { (*cursor, ai) };
        *sel = ids[lo..=hi].to_vec();
    } else {
        *anchor = Some(at.clone());
        *sel = vec![at.clone()];
    }
    *lead = Some(at);
}

/// "My Commits" match (logStore.ts:1190-1200, isMine verbatim): email equals the
/// user (ci), or the normalized author equals the normalized user string, or the
/// local parts match (normalization lowercases and drops non-letter/digit chars).
/// The engine's Commit has no per-row userName, so `name ?? user` collapses to the
/// user string (NOTE).
pub fn is_mine(author: &str, email: &str, me: Option<&str>) -> bool {
    let Some(me) = me else { return false };
    let norm = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect::<String>();
    let local = |s: &str| norm(s.split('@').next().unwrap_or(s));
    email.to_lowercase() == me.to_lowercase() || norm(author) == norm(me) || local(email) == local(me)
}

/// `signatureLabel` (GitLog.tsx:2851-2866, git's verification codes).
pub fn signature_label(code: &str) -> &'static str {
    match code {
        "G" => "Verified",
        "U" => "Good signature with unknown trust",
        "B" => "Bad signature",
        "X" => "Expired signature",
        "Y" => "Expired signing key",
        "R" => "Revoked signing key",
        "N" => "Unsigned",
        _ => "Could not verify",
    }
}

/// The file-count label (model.ts:168-171).
pub fn file_count(n: usize) -> String {
    if n == 1 { "1 file".to_string() } else { format!("{n} files") }
}

/// Committed-by line gate (GitLog.tsx:2790-2799).
pub fn shows_committer(c: &ide_vcs::Commit) -> bool {
    !c.committer.is_empty()
        && (c.committer != c.author
            || c.committer_email != c.email
            || (c.commit_time_ms - c.time_ms).abs() > f64::EPSILON)
}

/// A Branches-pane row (branches.ts:316-400 model, single repo): HEAD node → Local →
/// Remote per remote name → Tags; names containing `/` nest under folder nodes.
#[derive(Clone, Debug)]
pub struct BranchNode {
    pub key: String,
    pub label: String,
    pub depth: usize,
    pub kind: BranchNodeKind,
    pub current: bool,
    pub ahead: u32,
    pub behind: u32,
    pub upstream: Option<String>,
    /// The ref the row selects (folders/groups have none).
    pub path: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchNodeKind {
    Head,
    Group,
    Branch,
    Remote,
    Tag,
    Folder,
}

/// `buildBranchTree` + the filter rule (GitLog.tsx:429, branches.ts:453-477):
/// case-insensitive full-name containment; keeps folders + every group; the HEAD node
/// is dropped while searching.
pub fn branch_tree(branches: &[ide_vcs::Branch], tags: &[String], head: Option<&str>, query: &str) -> Vec<BranchNode> {
    let q = query.trim().to_lowercase();
    let searching = !q.is_empty();
    let keep = |name: &str| !searching || name.to_lowercase().contains(&q);
    let mut out: Vec<BranchNode> = Vec::new();
    if !searching {
        out.push(BranchNode {
            key: "head".into(),
            label: "HEAD (Current Branch)".into(),
            depth: 0,
            kind: BranchNodeKind::Head,
            current: false,
            ahead: 0,
            behind: 0,
            upstream: head.map(str::to_string),
            path: Some("HEAD".into()),
        });
    }
    out.push(group("g:local", "Local"));
    for b in branches.iter().filter(|b| !b.remote) {
        if !keep(&b.name) {
            continue;
        }
        let parts: Vec<&str> = b.name.split('/').collect();
        for i in 1..parts.len() {
            let fkey = format!("f:{}", parts[..i].join("/"));
            if !out.iter().any(|n| n.key == fkey) {
                out.push(BranchNode {
                    key: fkey,
                    label: parts[i - 1].into(),
                    depth: i - 1,
                    kind: BranchNodeKind::Folder,
                    current: false,
                    ahead: 0,
                    behind: 0,
                    upstream: None,
                    path: None,
                });
            }
        }
        out.push(BranchNode {
            key: format!("b:{}", b.name),
            label: parts.last().copied().unwrap_or("").into(),
            depth: parts.len() - 1,
            kind: BranchNodeKind::Branch,
            current: b.current,
            ahead: b.ahead,
            behind: b.behind,
            upstream: b.upstream.clone(),
            path: Some(b.name.clone()),
        });
    }
    out.push(group("g:remote", "Remote"));
    let mut remotes: Vec<&str> =
        branches.iter().filter(|b| b.remote).filter_map(|b| b.name.split('/').next()).collect();
    remotes.sort_unstable();
    remotes.dedup();
    for r in remotes {
        let any = branches.iter().any(|b| b.remote && keep(&b.name));
        if searching && !r.to_lowercase().contains(&q) && !any {
            continue;
        }
        out.push(BranchNode {
            key: format!("r:{r}"),
            label: r.into(),
            depth: 0,
            kind: BranchNodeKind::Remote,
            current: false,
            ahead: 0,
            behind: 0,
            upstream: None,
            path: Some(r.into()),
        });
        for b in branches.iter().filter(|b| {
            b.remote && b.name.starts_with(&format!("{r}/")) && (keep(&b.name) || r.to_lowercase().contains(&q))
        }) {
            out.push(BranchNode {
                key: format!("b:{}", b.name),
                label: b.name[r.len() + 1..].into(),
                depth: 1,
                kind: BranchNodeKind::Branch,
                current: false,
                ahead: b.ahead,
                behind: b.behind,
                upstream: None,
                path: Some(b.name.clone()),
            });
        }
    }
    out.push(group("g:tags", "Tags"));
    for t in tags.iter().filter(|t| keep(t)) {
        out.push(BranchNode {
            key: format!("t:{t}"),
            label: t.clone(),
            depth: 0,
            kind: BranchNodeKind::Tag,
            current: false,
            ahead: 0,
            behind: 0,
            upstream: None,
            path: Some(t.clone()),
        });
    }
    out
}

fn group(key: &str, label: &str) -> BranchNode {
    BranchNode {
        key: key.into(),
        label: label.into(),
        depth: 0,
        kind: BranchNodeKind::Group,
        current: false,
        ahead: 0,
        behind: 0,
        upstream: None,
        path: None,
    }
}

/// The Paths dialog's candidates (PathFilterDialog.tsx reads the repo tree; the shell
/// offers the union of the loaded page's changed paths — a declared approximation,
/// NOTE, the tree picker needs a lazy fs browse which W17's comparison flow reuses).
pub fn path_candidates(files: &[ide_vcs::ChangedFile], commits: &[ide_vcs::Commit]) -> Vec<String> {
    let _ = commits;
    let mut v: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    v.sort();
    v.dedup();
    v
}

/// Merge the Paths dialog's candidate list (W7 fix, 08): the repository-root listing
/// (directories already `/`-suffixed by the caller) plus session-restored / page-seen
/// paths. `.git` never appears; entries sort first by name with dirs kept distinct by
/// their trailing slash. The old dialog showed a HARDCODED list ("src", "docs",
/// "Cargo.toml") that need not exist in the repo: picking a fictional folder queried
/// `-- :(literal)src` and produced 0 rows, which is exactly what 08.narrowed caught.
/// Paths stay repo-relative with `/` separators — the engine's `rel_path` accepts the
/// relative form unchanged (never absolute, lessons §4.2/§4.3).
pub fn merge_path_candidates(entries: &[String], extra: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in entries.iter().chain(extra.iter()) {
        if e.is_empty() || e == ".git" || e == ".git/" || out.iter().any(|x| x == e) {
            continue;
        }
        out.push(e.clone());
    }
    out.sort();
    out
}

/// The verbatim Go-to-Hash miss notification (historyActions.tsx:272 —
/// `` `'${rev}' was not found in the log` ``; the text-catalog key is
/// `"'{rev}' was not found in the log"` (zh.json:1772 et al. — en falls through to the
/// key)). One format string so the view, the poll and the test share it byte-for-byte.
pub fn miss_notify_text(rev: &str) -> String {
    format!("'{rev}' was not found in the log")
}

/// The recent-filters label (GitLog.tsx:1025-1037): non-empty parts joined " · ",
/// else "All commits".
pub fn recent_label(f: &LogFilters) -> String {
    let parts = [
        f.range.clone().unwrap_or_default(),
        f.branches.join(", "),
        f.authors.join(", "),
        f.text.clone(),
        f.path.clone().unwrap_or_default(),
        f.paths.join(", "),
        f.date.as_ref().map(|d| d.label.clone()).unwrap_or_default(),
    ];
    let joined = parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" \u{b7} ");
    if joined.is_empty() { "All commits".into() } else { joined }
}

/// Group the changed-file list by directory (fileTree.ts:15-70): single-child
/// directory chains merge into one label (`src/app`), dirs first sorted by name then
/// files; flat mode sorts by path (GitLog.tsx:2989).
#[derive(Clone, Debug)]
pub struct FileRow {
    pub key: String,
    pub label: String,
    pub depth: usize,
    pub dir: bool,
    pub kind: Option<ide_vcs::ChangeKind>,
    pub old_path: Option<String>,
    pub added: u32,
    pub removed: u32,
}

pub fn file_rows(files: &[ide_vcs::ChangedFile], stats: &[ide_vcs::FileLineStats], group: bool) -> Vec<FileRow> {
    let stat = |path: &str| stats.iter().find(|s| s.path == path);
    if !group {
        let mut rows: Vec<FileRow> = files
            .iter()
            .map(|f| FileRow {
                key: f.path.clone(),
                label: f.path.clone(),
                depth: 0,
                dir: false,
                kind: Some(f.kind),
                old_path: f.old_path.clone(),
                added: stat(&f.path).map(|s| s.added).unwrap_or(0),
                removed: stat(&f.path).map(|s| s.removed).unwrap_or(0),
            })
            .collect();
        rows.sort_by(|a, b| a.label.cmp(&b.label));
        return rows;
    }
    #[derive(Default)]
    struct Node {
        kids: std::collections::BTreeMap<String, Node>,
        files: Vec<usize>,
    }
    let mut root = Node::default();
    for (i, f) in files.iter().enumerate() {
        let parts: Vec<&str> = f.path.split('/').collect();
        let mut node = &mut root;
        for p in &parts[..parts.len().saturating_sub(1)] {
            node = node.kids.entry((*p).to_string()).or_default();
        }
        node.files.push(i);
    }
    fn walk(
        node: &Node,
        files: &[ide_vcs::ChangedFile],
        stats: &[ide_vcs::FileLineStats],
        depth: usize,
        prefix: &str,
        rows: &mut Vec<FileRow>,
    ) {
        for (name, kid) in &node.kids {
            // Merge the single-child directory chain into one label.
            let mut label = name.clone();
            let mut cur = kid;
            while cur.kids.len() == 1 && cur.files.is_empty() {
                let (only_name, only) = cur.kids.iter().next().unwrap();
                label = format!("{label}/{only_name}");
                cur = only;
            }
            rows.push(FileRow {
                key: format!("{prefix}{label}/"),
                label: label.clone(),
                depth,
                dir: true,
                kind: None,
                old_path: None,
                added: 0,
                removed: 0,
            });
            walk(cur, files, stats, depth + 1, &format!("{prefix}{label}/"), rows);
        }
        let mut fs = node.files.clone();
        fs.sort_by_key(|i| files[*i].path.clone());
        for i in fs {
            let f = &files[i];
            let base = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
            let s = stats.iter().find(|s| s.path == f.path);
            rows.push(FileRow {
                key: f.path.clone(),
                label: base,
                depth,
                dir: false,
                kind: Some(f.kind),
                old_path: f.old_path.clone(),
                added: s.map(|s| s.added).unwrap_or(0),
                removed: s.map(|s| s.removed).unwrap_or(0),
            });
        }
    }
    let mut rows = Vec::new();
    walk(&root, files, stats, 0, "", &mut rows);
    rows
}

/// Painted lane geometry for one graph row (V4 miss #2: the graph is REAL
/// strokes + node discs, never glyph text). Mirror of GraphCell's SVG painting
/// (GitLog.tsx:2232-2341): up segments y 0→13 then down 13→26, x(lane)=7+lane*14,
/// stroke 1.4 (2.8 while the edge is hovered/selected), square caps (butt + dashes
/// "2 2" when dashed), the long-edge chevron `M{x-3} {y∓4}L{x} {y}L{x+3} {y∓4}` and
/// the node disc (r 3.8; HEAD r 5 ring + inner 2.5, GitLog.tsx:2330-2341).
pub fn paint_row_shape(row: &GraphRow, head: bool, highlight: Option<&str>, palette: &[rune::Color; 8]) -> rune::Shape {
    let cy = ROW / 2.0;
    let mut sh = rune::Shape::new();
    let draw = |sh: rune::Shape, s: &loggraph::GraphSegment, up: bool| -> rune::Shape {
        let mut sh = sh;
        let color = palette[loggraph::lane_color(s.color)];
        let strong = highlight.is_some_and(|h| h == s.edge);
        let w = if strong { 2.8 } else { 1.4 };
        let x0 = lane_x_of(s.from_x.unwrap_or(s.from as f32));
        let x1 = lane_x_of(s.to_x.unwrap_or(s.to as f32));
        let (y0, y1) = if up { (0.0, cy) } else { (cy, ROW) };
        if s.dashed {
            let style = rune::StrokeStyle::new().with_cap(rune::LineCap::Butt).with_dash_array([2.0, 2.0]);
            sh = sh.stroke_styled([[x0, y0], [x1, y1]], false, w, style, color);
        } else {
            sh = sh.stroke_with([[x0, y0], [x1, y1]], false, w, rune::LineCap::Square, color);
        }
        if let Some(dir) = s.arrow {
            let (px, py) = if dir < 0 { (x0, y0) } else { (x1, y1) };
            let dy = if dir < 0 { 4.0 } else { -4.0 };
            sh = sh.stroke_with(
                [[px - 3.0, py + dy], [px, py], [px + 3.0, py + dy]],
                false,
                w,
                rune::LineCap::Square,
                color,
            );
        }
        sh
    };
    for s in &row.up {
        sh = draw(sh, s, true);
    }
    for s in &row.down {
        sh = draw(sh, s, false);
    }
    let nx = lane_x_of(row.lane as f32);
    let color = palette[loggraph::lane_color(row.color)];
    if head {
        // HEAD node: r 5 filled with the ROW background, 1.5 stroke in the lane colour,
        // inner r 2.5 dot (the reference's ring; the shell fills bg_app underneath).
        sh = sh.fill_diagram_path(rune::DiagramPathSpec::ellipse([nx, cy], 5.0, 5.0), crate::theme::tokens().bg_app);
        sh = sh.stroke_with(circle_points(nx, cy, 5.0), true, 1.5, rune::LineCap::Butt, color);
        sh = sh.fill_diagram_path(rune::DiagramPathSpec::ellipse([nx, cy], 2.5, 2.5), color);
    } else {
        sh = sh.fill_diagram_path(rune::DiagramPathSpec::ellipse([nx, cy], 3.8, 3.8), color);
    }
    sh
}

/// 16-gon ring approximation for the HEAD node's stroke (Shape has stroke ops only).
fn circle_points(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    (0..16)
        .map(|i| {
            let a = std::f32::consts::PI * 2.0 * i as f32 / 16.0;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

fn lane_x_of(lane: f32) -> f32 {
    LANE / 2.0 + lane * LANE
}

/// `vcs_log_refs` inverted (logStore.ts:938-940): commit id → decoration names,
/// ordered HEAD → local → remote → tag (git's decorate order).
pub fn invert_refs(raw: &std::collections::BTreeMap<String, String>) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (name, id) in raw {
        out.entry(id.clone()).or_default().push(name.clone());
    }
    for v in out.values_mut() {
        v.sort_by_key(|n| match n.as_str() {
            "HEAD" => 0,
            s if s.starts_with("tag: ") => 3,
            s if s.contains('/') => 2,
            _ => 1,
        });
    }
    out
}

/// Speed-search matching (logSearch.ts:6-44 + GitLog.tsx:1478-1526): every
/// whitespace-separated word must be a case-insensitive SUBSEQUENCE of the row's
/// visible column text.
pub fn speed_match(haystack: &str, query: &str) -> bool {
    let hay: Vec<char> = haystack.to_lowercase().chars().collect();
    query.split_whitespace().all(|word| {
        let needle: Vec<char> = word.to_lowercase().chars().collect();
        if needle.is_empty() {
            return true;
        }
        let mut it = hay.iter();
        it.any(|c| *c == needle[0]) && needle[1..].iter().all(|n| it.any(|c| c == n))
    })
}

/// Row visible text for speed search (summary, refs, author, date-ish, hash — the
/// reference joins its visible columns; single repo skips [repo]).
pub fn row_search_text(c: &ide_vcs::Commit) -> String {
    format!("{} {} {} {}", c.summary, c.refs.join(" "), c.author, c.short_id)
}

/// `reachableFrom` (graph.ts:268-276): ids reachable from heads over the loaded rows.
pub fn reachable_from(commits: &[GraphCommit], heads: &[String]) -> HashSet<String> {
    let mut out: HashSet<String> = heads.iter().cloned().collect();
    if out.is_empty() {
        return out;
    }
    for c in commits {
        if out.contains(&c.id) {
            for p in &c.parents {
                out.insert(p.clone());
            }
        }
    }
    out
}

/// Go to Child / Parent among the loaded rows (GitLog.tsx:1528-1548; the reference
/// asks a chooser dialog when several exist — the shell reveals the first and says so,
/// NOTE).
pub fn find_child(commits: &[ide_vcs::Commit], id: &str) -> Option<String> {
    commits.iter().find(|c| c.parents.iter().any(|p| p == id)).map(|c| c.id.clone())
}

pub fn find_parent(commits: &[ide_vcs::Commit], id: &str) -> Option<String> {
    let c = commits.iter().find(|x| x.id == id)?;
    c.parents.iter().find(|p| commits.iter().any(|x| &x.id == *p)).cloned()
}

pub fn index_of(ids: &[String], id: &str) -> Option<usize> {
    ids.iter().position(|x| x == id)
}

/// `toggleBookmark` (logStore bookmarks map): insert/remove, return the new state.
pub fn toggle_bookmark(map: &mut HashMap<String, String>, key: String, summary: String) -> bool {
    if map.remove(&key).is_some() {
        false
    } else {
        map.insert(key, summary);
        true
    }
}

/// `toggleRepository`-style membership toggle (used by the branch popup rows).
pub fn push_or_toggle(v: &mut Vec<String>, name: &str) {
    match v.iter().position(|x| x == name) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(name.to_string()),
    }
}

// ---- persistence (recents dir blobs, lessons §4.13) --------------------------

/// Adds a path set to the recent list (cap 5 — the reference's recentFilterValues).
pub fn push_path_recent(recents: &mut Vec<Vec<String>>, paths: &[String]) {
    if paths.is_empty() {
        return;
    }
    recents.retain(|r| r != paths);
    recents.push(paths.to_vec());
    if recents.len() > 5 {
        recents.remove(0);
    }
}

pub fn bookmarks_file(dir: &std::path::Path) -> PathBuf {
    dir.join("git-log-bookmarks.json")
}

pub fn load_bookmarks(dir: &std::path::Path) -> HashMap<String, String> {
    std::fs::read_to_string(bookmarks_file(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_bookmarks(dir: &std::path::Path, map: &HashMap<String, String>) {
    write_json_atomic(&bookmarks_file(dir), &serde_json::to_value(map).unwrap_or_default());
}

pub fn options_file(dir: &std::path::Path) -> PathBuf {
    dir.join("git-log-options.json")
}

pub fn load_options(dir: &std::path::Path) -> LogOptions {
    std::fs::read_to_string(options_file(dir))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .map(|v| LogOptions::from_json(&v))
        .unwrap_or_default()
}

pub fn save_options(dir: &std::path::Path, o: &LogOptions) {
    write_json_atomic(&options_file(dir), &o.to_json());
}

/// The session file (logStore.ts:553): tabs / bookmarks / per-view filters — the shell
/// persists filters + recents (no multi-tab park yet, NOTE G9 [behavior] per-tab).
pub fn session_file(dir: &std::path::Path) -> PathBuf {
    dir.join("git-log-session.json")
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct Session {
    pub filters: FiltersJson,
    pub recents: Vec<FiltersJson>,
    pub path_recents: Vec<Vec<String>>,
}

/// JSON mirror of LogFilters (Vec<String> paths instead of IpcPath).
#[derive(serde::Serialize, serde::Deserialize, Default, Clone, PartialEq)]
pub struct FiltersJson {
    #[serde(default)]
    pub branches: Vec<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub match_case: bool,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub date_label: Option<String>,
    #[serde(default)]
    pub date_after: Option<f64>,
    #[serde(default)]
    pub date_before: Option<f64>,
}

impl From<&LogFilters> for FiltersJson {
    fn from(f: &LogFilters) -> Self {
        Self {
            branches: f.branches.clone(),
            authors: f.authors.clone(),
            text: f.text.clone(),
            regex: f.regex,
            match_case: f.match_case,
            path: f.path.clone(),
            paths: f.paths.clone(),
            range: f.range.clone(),
            date_label: f.date.as_ref().map(|d| d.label.clone()),
            date_after: f.date.as_ref().and_then(|d| d.after),
            date_before: f.date.as_ref().and_then(|d| d.before),
        }
    }
}

impl From<&FiltersJson> for LogFilters {
    fn from(j: &FiltersJson) -> Self {
        Self {
            branches: j.branches.clone(),
            authors: j.authors.clone(),
            text: j.text.clone(),
            regex: j.regex,
            match_case: j.match_case,
            path: j.path.clone(),
            paths: j.paths.clone(),
            range: j.range.clone(),
            date: j.date_label.as_ref().map(|label| LogDate {
                label: label.clone(),
                after: j.date_after,
                before: j.date_before,
            }),
        }
    }
}

pub fn load_session(dir: &std::path::Path) -> Session {
    std::fs::read_to_string(session_file(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_session(dir: &std::path::Path, session: &Session) {
    write_json_atomic(&session_file(dir), &serde_json::to_value(session).unwrap_or_default());
}

fn write_json_atomic(path: &std::path::Path, value: &serde_json::Value) {
    if let Ok(json) = serde_json::to_string_pretty(value) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(id: &str, parents: &[&str]) -> ide_vcs::Commit {
        ide_vcs::Commit {
            id: id.into(),
            short_id: id.chars().take(7).collect(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            graph_parents: None,
            graph_dashed: Vec::new(),
            history_path: None,
            log_position: None,
            log_total: None,
            graph_boundary_parents: Vec::new(),
            on_current_branch: None,
            author: String::new(),
            email: String::new(),
            committer: String::new(),
            committer_email: String::new(),
            time_ms: 0.0,
            summary: String::new(),
            message: String::new(),
            message_truncated: false,
            refs: Vec::new(),
            commit_time_ms: 0.0,
            dashed: Vec::new(),
        }
    }

    #[test]
    fn w7_relative_date_buckets_fixed_clock() {
        // Hotfix 10: injected offset 0 keeps the pre-fix UTC lane these evidence
        // fixtures pin (they author commits at UTC stamps), so the expectations —
        // and the bucketing GRAMMAR — are unchanged; only the live path moved to
        // the machine's local zone via local_offset_secs().
        assert_eq!(format_timestamp_at(1000.0, 1000.0 + 30_000.0, 0), "Moments ago");
        assert_eq!(format_timestamp_at(1000.0, 1000.0 + 5.0 * 60_000.0, 0), "5 min ago");
        assert_eq!(format_timestamp_at(0.0, 59.0 * 60_000.0, 0), "59 min ago");
        // Today 07:24 (V4 miss #1's exact shape; evidence commits pin UTC dates).
        let day_start = 1_700_000_000_000.0_f64;
        let day_start = (day_start / DAY_MS).floor() * DAY_MS;
        assert_eq!(
            format_timestamp_at(day_start + (7.0 * 60.0 + 24.0) * 60_000.0, day_start + 20.0 * 3_600_000.0, 0),
            "Today 07:24"
        );
        assert_eq!(format_timestamp_at(day_start - DAY_MS + 60_000.0, day_start + 60_000.0, 0), "Yesterday 00:01");
        let old = format_timestamp_at(day_start - 20.0 * DAY_MS, day_start, 0);
        assert_eq!(old.len(), 10, "dd.MM.yyyy: {old}");
        assert_eq!(&old[2..3], ".");
    }

    #[test]
    fn w7_clock_and_iso_days() {
        assert_eq!(clock_at(7.0 * 3_600_000.0 + 24.0 * 60_000.0, 0), "07:24");
        assert_eq!(clock_at(DAY_MS - 60_000.0, 0), "23:59");
        assert_eq!(iso_day_at(0.0, 0), "1970-01-01");
        // Hotfix 10: same instant, local frame (+08:00) — 01.01 instead of 31.12.
        assert_eq!(clock_at(0.0, 8 * 3600), "08:00");
        assert_eq!(iso_day_at(-1.0, 8 * 3600), "1970-01-01");
        assert_eq!(iso_day_at(-1.0, 0), "1969-12-31");
    }

    #[test]
    fn h10_local_zone_buckets_and_clock() {
        // The reference frame (dateFormat.ts:78-91): local day + local HH:mm.
        // A 19:44 LOCAL commit, 20:50 LOCAL same day (66 min delta — past the
        // "min ago" lane), on a +08:00 box. The epoch UTC reading is 11:44,
        // exactly what the pre-fix shell rendered (journey: "Today 11:44").
        let day_start = 1_700_000_000_000.0_f64;
        let day_start = (day_start / DAY_MS).floor() * DAY_MS;
        let off = 8 * 3600;
        let commit = day_start + (11.0 * 3_600_000.0 + 44.0 * 60_000.0); // 11:44Z = 19:44+08
        let now = day_start + (12.0 * 3_600_000.0 + 50.0 * 60_000.0); // 12:50Z = 20:50+08
        assert_eq!(format_timestamp_at(commit, now, off), "Today 19:44");
        assert_eq!(format_timestamp_at(commit, now, 0), "Today 11:44"); // old lane still reachable
        // Local day-boundary flip: 23:30 LOCAL commit vs 00:40 LOCAL next day (70 min)
        // — SAME UTC day (15:30Z vs 16:40Z), so the pre-fix UTC frame said "Today 15:30".
        let commit2 = day_start + (15.0 * 3_600_000.0 + 30.0 * 60_000.0);
        let now2 = day_start + (16.0 * 3_600_000.0 + 40.0 * 60_000.0);
        assert_eq!(format_timestamp_at(commit2, now2, off), "Yesterday 23:30");
        assert_eq!(format_timestamp_at(commit2, now2, 0), "Today 15:30");
        // Negative zone: -05:00 box, 04:30Z commit / 06:10Z now → local 23:30 day-1 vs 01:10.
        let commit3 = day_start + (4.0 * 3_600_000.0 + 30.0 * 60_000.0);
        let now3 = day_start + (6.0 * 3_600_000.0 + 10.0 * 60_000.0);
        assert_eq!(format_timestamp_at(commit3, now3, -5 * 3600), "Yesterday 23:30");
        assert_eq!(format_timestamp_at(commit3, now3, 0), "Today 04:30");
        // Delta lanes are offset-invariant.
        assert_eq!(format_timestamp_at(commit2, commit2 + 30_000.0, 14 * 3600), "Moments ago");
        assert_eq!(format_timestamp_at(commit2, commit2 + 25.0 * 60_000.0, -12 * 3600), "25 min ago");
    }

    #[test]
    fn h10_clock_at_wraps_across_utc_days() {
        assert_eq!(clock_at(0.0, 8 * 3600), "08:00");
        assert_eq!(clock_at(0.0, -2 * 3600), "22:00"); // previous UTC day, still 22:00
        assert_eq!(clock_at(DAY_MS - 1.0, 61 * 60), "01:00"); // offset > 1h across midnight
        // Older-than-Yesterday bucket uses the LOCAL civil day: 1969-12-31 23:59:59.999Z
        // is 1970-01-01 07:59 at +08:00 → dd.MM.yyyy must flip to the next local day.
        let epoch_minus_1ms = -1.0;
        let now_far = 40.0 * 365.0 * DAY_MS;
        assert_eq!(format_timestamp_at(epoch_minus_1ms, now_far, 8 * 3600), "01.01.1970");
        assert_eq!(format_timestamp_at(epoch_minus_1ms, now_far, 0), "31.12.1969");
    }

    #[test]
    fn h10_live_offset_is_sane_and_cached() {
        let a = local_offset_secs();
        let b = local_offset_secs();
        assert_eq!(a, b, "OnceLock cache stable");
        assert!((-14 * 3600..=14 * 3600).contains(&a), "zone offset {a} out of ±14h");
        assert_eq!(a % 60, 0, "whole-minute zone");
        // The live clock agrees with the injected pure function on the same instant.
        let ms = 1_700_000_000_000.0;
        assert_eq!(clock_of(ms), clock_at(ms, a));
        assert_eq!(to_local_ms(ms), ms + a as f64 * 1000.0);
        // OS-parity: unless the harness hook pins the value, the resolved offset IS
        // rune::LocalTime's (GetDynamicTimeZoneInformation) — and the shell's minute
        // math matches rune's calendar math at a FIXED instant under rune's own offset,
        // so the assertion also holds on a DST box mid-run.
        if std::env::var("GITRUNE_TZ_OFFSET").is_err() {
            let now = crate::stash::now_ms();
            assert_eq!(a, i64::from(rune::LocalTime::at(now).offset), "offset == OS source");
        }
        let ms2 = 1_700_000_123_456i64;
        let lt = rune::LocalTime::at(ms2);
        let shown = clock_at(ms2 as f64, i64::from(lt.offset));
        let (hh, mm) = shown.split_once(':').unwrap();
        assert_eq!((hh.parse::<u32>().unwrap(), mm.parse::<u32>().unwrap()), (lt.hour, lt.minute));
    }

    #[test]
    fn w7_date_range_label_formats() {
        // logStore.ts:157-159 verbatim forms.
        let day = |s: &str| {
            let p: Vec<i64> = s.split('-').map(|x| x.parse().unwrap()).collect();
            let days = (p[0] - 1970) * 365
                + (p[0] - 1969) / 4
                + [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][(p[1] - 1) as usize]
                + p[2]
                - 1;
            days as f64 * DAY_MS
        };
        // Hotfix 10: injected offset 0 pins the UTC frame these w7 fixtures use
        // (the live lane now shifts into the local day frame via date_range_label).
        assert_eq!(date_range_label_at(Some(day("2024-01-01")), Some(day("2024-01-11")), 0), "2024-01-01 – 2024-01-10");
        assert_eq!(date_range_label_at(Some(day("2024-01-01")), None, 0), "after 2024-01-01");
        assert_eq!(date_range_label_at(None, Some(day("2024-01-06")), 0), "until 2024-01-05");
        assert_eq!(date_range_label_at(None, None, 0), "");
        // Local frame: a bound 1 ms before UTC midnight lands on the NEXT local day
        // at +08:00 (the reference's getFullYear/getMonth/getDate read local fields).
        assert_eq!(date_range_label_at(Some(-1.0), None, 8 * 3600), "after 1970-01-01");
        assert_eq!(date_range_label_at(Some(-1.0), None, 0), "after 1969-12-31");
    }

    #[test]
    fn w7_ref_labels_port_order_and_absorb() {
        let remote: HashSet<String> = ["origin/main".to_string(), "origin/dev".to_string()].into_iter().collect();
        let refs = ["HEAD".to_string(), "main".to_string(), "origin/main".to_string(), "tag: v1".to_string()];
        // Compact (default): HEAD dropped next to branches, origin/main absorbed.
        let out = ref_labels(&refs, true, false, &remote);
        assert_eq!(
            out.iter().map(|l| (l.kind, l.text.clone())).collect::<Vec<_>>(),
            vec![(RefKind::Local, "origin & main".to_string()), (RefKind::Tag, String::new())]
        );
        assert_eq!(out[0].title, "main, origin/main");
        assert_eq!(out[1].title, "v1");
        // Non-compact + tagNames: HEAD first, tag named last.
        let out = ref_labels(&refs, false, true, &remote);
        assert_eq!(out[0], RefLabel { kind: RefKind::Head, text: "HEAD".into(), title: "HEAD".into() });
        assert_eq!(out.last().unwrap().text, "v1");
        // HEAD alone keeps its badge even when compact.
        let solo = vec!["HEAD".to_string()];
        assert_eq!(ref_labels(&solo, true, false, &HashSet::new()).len(), 1);
        // Unknown remote falls back to the slash rule.
        let out = ref_labels(&["origin/x".to_string()], true, false, &HashSet::new());
        assert_eq!(out[0].kind, RefKind::Remote);
    }

    #[test]
    fn w7_query_assembly_matches_reference_fields() {
        let mut f = LogFilters::default();
        f.branches = vec!["main".into(), "feature".into()];
        f.authors = vec!["ME".into()];
        f.text = "  fix  ".into();
        f.regex = true;
        f.paths = vec!["src/a.rs".into()];
        f.range = Some("@{u}..HEAD a..b".into());
        f.date = Some(LogDate { label: "Last 7 Days".into(), after: Some(1000.0), before: None });
        let o = LogOptions { sort: "date", ..Default::default() };
        let q = build_query(&f, &o, Some("Zoe <zoe@corp.test>"), &ide_core::settings::VcsSettings::default());
        assert_eq!(q.branches, vec!["main", "feature"]);
        assert_eq!(q.authors, vec!["Zoe <zoe@corp.test>"]);
        assert!(q.authors_exact);
        assert_eq!(q.text.as_deref(), Some("fix"));
        assert!(q.text_regex && !q.text_match_case);
        assert_eq!(q.paths.len(), 1);
        assert_eq!(q.ranges, vec!["@{u}..HEAD", "a..b"]);
        assert_eq!(q.since_ms, Some(1000.0));
        assert_eq!(q.until_ms, None);
        assert!(matches!(q.order, ide_vcs::LogOrder::Date));
        assert!(q.summary_only && q.limit == PAGE && q.seek.is_none());
        // Topo is the engine's default and the shell's "topo" mapping.
        let q = build_query(&LogFilters::default(), &LogOptions { sort: "topo", ..Default::default() }, None, &ide_core::settings::VcsSettings::default());
        assert!(matches!(q.order, ide_vcs::LogOrder::Topo));
    }

    #[test]
    fn w7_selection_model_click_shift_ctrl() {
        let ids: Vec<String> = (0..5).map(|i| format!("c{i}")).collect();
        let mut sel = Vec::new();
        let mut anchor = None;
        let mut lead = None;
        pick(&ids, &mut sel, &mut anchor, &mut lead, "c1", false, false);
        assert_eq!(sel, vec!["c1".to_string()]);
        pick(&ids, &mut sel, &mut anchor, &mut lead, "c3", true, false);
        assert_eq!(sel, vec!["c1".to_string(), "c2".to_string(), "c3".to_string()], "anchor first kept");
        assert_eq!(lead.as_deref(), Some("c3"));
        pick(&ids, &mut sel, &mut anchor, &mut lead, "c0", false, true);
        assert!(sel.contains(&"c0".to_string()));
        pick(&ids, &mut sel, &mut anchor, &mut lead, "c2", false, true);
        assert!(!sel.contains(&"c2".to_string()), "ctrl toggles off");
        pick(&ids, &mut sel, &mut anchor, &mut lead, "c4", false, false);
        assert_eq!(sel, vec!["c4".to_string()], "plain click selects only");
        // Shift without an anchor degrades to a single pick.
        anchor = None;
        pick(&ids, &mut sel, &mut anchor, &mut lead, "c2", true, false);
        assert_eq!(sel, vec!["c2".to_string()]);
    }

    #[test]
    fn w7_key_move_page_and_extend() {
        let ids: Vec<String> = (0..50).map(|i| format!("c{i}")).collect();
        let mut cursor = 0usize;
        let mut sel = Vec::new();
        let mut anchor = None;
        let mut lead = None;
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, 1, false, true);
        assert_eq!(cursor, 20);
        assert_eq!(sel, vec!["c20".to_string()]);
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, 1, true, false);
        assert_eq!(cursor, 21);
        assert_eq!(sel.first().unwrap(), "c20");
        assert_eq!(sel.last().unwrap(), "c21");
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, 100, false, true);
        assert_eq!(cursor, 49, "clamped to the last row");
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, -100, false, false);
        assert_eq!(cursor, 0, "clamped to the first row");
    }

    #[test]
    fn w7_graph_input_prefers_graph_parents_and_boundary() {
        let mut c = commit("m", &["b", "f"]);
        c.graph_parents = Some(vec!["b".into(), "old".into()]);
        c.graph_dashed = vec![false, true];
        c.graph_boundary_parents = vec!["old".into()];
        c.refs = vec!["HEAD".into()];
        let g = graph_commits(&[c]);
        assert_eq!(g[0].parents, vec!["b", "old"]);
        assert_eq!(g[0].dashed, vec![false, true]);
        assert_eq!(g[0].edge_types, vec![loggraph::EdgeKind::Normal, loggraph::EdgeKind::Shallow]);
        // No graph_parents → revision parents (engine default when unfiltered).
        let p = graph_commits(&[commit("x", &["y"])]);
        assert_eq!(p[0].parents, vec!["y"]);
    }

    #[test]
    fn w7_layout_pipeline_compacts_and_produces_lane_rows() {
        let m = commit("m", &["b", "f"]);
        let mut f = commit("f", &["a"]);
        f.id = "f".into();
        let b = commit("b", &["a"]);
        let a = commit("a", &[]);
        let rows = layout_graph(&[m, f, b, a], &LogOptions::default(), &HashSet::new());
        assert_eq!(rows.len(), 4);
        // The merge opened a second lane somewhere (V4 miss #2: lanes exist at all).
        assert!(rows.iter().any(|r| r.width > 1), "the merge row spans 2 lanes");
        assert_eq!(rows[0].lane, 0);
    }

    #[test]
    fn w7_is_mine_rules() {
        // isMine's three arms, evaluated against the bare user string the shell
        // stores (user.email else user.name; logStore.ts:166-173).
        assert!(is_mine("Zoe", "zoe@corp.test", Some("zoe@corp.test")), "email equals");
        assert!(is_mine("Zoe", "zoe@corp.test", Some("ZOE")), "normalized author");
        assert!(is_mine("Zoe", "zoe@other.test", Some("zoe@corp.test")), "local-part match");
        assert!(!is_mine("Bob", "bob@corp.test", Some("zoe@corp.test")));
        assert!(!is_mine("Zoe", "zoe@corp.test", None));
        // The reference's user is the email-or-name string, not "Name <mail>":
        // normalized equality still matches when it is ("Zoe Q" -> "ZoeQ").
        assert!(is_mine("Zoe Q", "x@corp.test", Some("Zoe Q")));
    }

    #[test]
    fn w7_signature_count_and_committer_labels() {
        assert_eq!(signature_label("G"), "Verified");
        assert_eq!(signature_label("N"), "Unsigned");
        assert_eq!(signature_label("?"), "Could not verify");
        assert_eq!(file_count(1), "1 file");
        assert_eq!(file_count(7), "7 files");
        assert!(!shows_committer(&commit("m", &[])), "no committer");
        let mut d = commit("m", &[]);
        d.author = "Zoe".into();
        d.email = "z@x".into();
        d.committer = "Zoe".into();
        d.committer_email = "z@x".into();
        assert!(!shows_committer(&d), "identical to author hides the line");
        d.commit_time_ms = 5.0;
        assert!(shows_committer(&d), "different commit time shows it");
    }

    #[test]
    fn w7_branch_tree_groups_nesting_and_filter() {
        let branches = vec![
            ide_vcs::Branch {
                name: "main".into(),
                remote: false,
                current: true,
                upstream: Some("origin/main".into()),
                ahead: 2,
                behind: 0,
                last_commit_ms: 0.0,
                commit: String::new(),
            },
            ide_vcs::Branch {
                name: "feat/x".into(),
                remote: false,
                current: false,
                upstream: None,
                ahead: 0,
                behind: 1,
                last_commit_ms: 0.0,
                commit: String::new(),
            },
            ide_vcs::Branch {
                name: "origin/main".into(),
                remote: true,
                current: false,
                upstream: None,
                ahead: 0,
                behind: 0,
                last_commit_ms: 0.0,
                commit: String::new(),
            },
        ];
        let tags = vec!["v1.0".to_string()];
        let all = branch_tree(&branches, &tags, Some("main"), "");
        let keys: Vec<&str> = all.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(keys[0], "head");
        assert!(keys.contains(&"g:local") && keys.contains(&"g:remote") && keys.contains(&"g:tags"));
        assert!(keys.contains(&"b:main") && keys.contains(&"f:feat") && keys.contains(&"b:feat/x"));
        assert!(keys.contains(&"r:origin") && keys.contains(&"b:origin/main") && keys.contains(&"t:v1.0"));
        let main = all.iter().find(|n| n.key == "b:main").unwrap();
        assert!(main.current && main.ahead == 2);
        let feat = all.iter().find(|n| n.key == "b:feat/x").unwrap();
        assert_eq!(feat.depth, 1);
        // Searching drops the HEAD node, keeps folders + matching branches (536-544).
        let f = branch_tree(&branches, &tags, Some("main"), "feat");
        let keys: Vec<&str> = f.iter().map(|n| n.key.as_str()).collect();
        assert!(!keys.contains(&"head"));
        assert!(keys.contains(&"f:feat") && keys.contains(&"b:feat/x") && keys.contains(&"g:local"));
        assert!(!keys.contains(&"b:main"));
        let none = branch_tree(&branches, &tags, Some("main"), "zzz");
        assert!(none.iter().all(|n| n.kind == BranchNodeKind::Group || n.kind == BranchNodeKind::Head));
    }

    #[test]
    fn w7_bookmarks_toggle_and_persist_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut map = load_bookmarks(dir.path());
        assert!(map.is_empty());
        assert!(toggle_bookmark(&mut map, "aa11".into(), "subject a".into()));
        save_bookmarks(dir.path(), &map);
        let back = load_bookmarks(dir.path());
        assert_eq!(back.get("aa11").map(String::as_str), Some("subject a"));
        assert!(!toggle_bookmark(&mut map, "aa11".into(), "subject a".into()));
        save_bookmarks(dir.path(), &map);
        assert!(load_bookmarks(dir.path()).is_empty(), "persisted removal");
    }

    #[test]
    fn w7_options_roundtrip_with_validation() {
        let dir = tempfile::tempdir().unwrap();
        let mut o = LogOptions::default();
        o.sort = "topo";
        o.show_hash = true;
        save_options(dir.path(), &o);
        let back = load_options(dir.path());
        assert_eq!(back, o);
        // Corrupt enum + wrong-type bool keep defaults (parseLogOptions).
        let bad = serde_json::json!({"sort": "bogus", "compactRefs": "yes"});
        let v = LogOptions::from_json(&bad);
        assert_eq!(v.sort, "date");
        assert!(v.compact_refs);
        assert!(query_option_changed(&LogOptions::default(), &LogOptions { sort: "topo", ..Default::default() }));
        assert!(query_option_changed(&LogOptions::default(), &LogOptions { no_merges: true, ..Default::default() }));
        assert!(!query_option_changed(&LogOptions::default(), &LogOptions { show_hash: true, ..Default::default() }));
    }

    #[test]
    fn w7_session_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut f = LogFilters::default();
        f.branches = vec!["main".into()];
        f.text = "log".into();
        f.date = Some(LogDate { label: "Last 7 Days".into(), after: Some(9.0), before: None });
        let mut recent2 = f.clone();
        recent2.authors = vec!["Zoe <z@x>".into()];
        let s = Session {
            filters: FiltersJson::from(&f),
            recents: vec![FiltersJson::from(&recent2)],
            path_recents: vec![vec!["src/app".into()]],
        };
        save_session(dir.path(), &s);
        let back = load_session(dir.path());
        let rf = LogFilters::from(&back.filters);
        assert_eq!(rf, f);
        assert_eq!(LogFilters::from(&back.recents[0]), recent2);
        assert_eq!(back.path_recents[0], vec!["src/app".to_string()]);
    }

    #[test]
    fn w7_invert_refs_orders_decorations() {
        let mut raw = std::collections::BTreeMap::new();
        raw.insert("HEAD".to_string(), "aaa".to_string());
        raw.insert("main".to_string(), "aaa".to_string());
        raw.insert("tag: v1".to_string(), "aaa".to_string());
        raw.insert("origin/main".to_string(), "bbb".to_string());
        let out = invert_refs(&raw);
        assert_eq!(out["aaa"], vec!["HEAD".to_string(), "main".to_string(), "tag: v1".to_string()]);
        assert_eq!(out["bbb"], vec!["origin/main".to_string()]);
        assert!(!out.contains_key("ccc"));
    }

    #[test]
    fn w7_file_rows_group_dirs_first_flat_sorts() {
        let files = vec![
            ide_vcs::ChangedFile {
                path: "src/app/model.rs".into(),
                kind: ide_vcs::ChangeKind::Modified,
                old_path: None,
            },
            ide_vcs::ChangedFile { path: "README.md".into(), kind: ide_vcs::ChangeKind::Added, old_path: None },
            ide_vcs::ChangedFile { path: "src/app/ui.rs".into(), kind: ide_vcs::ChangeKind::Deleted, old_path: None },
        ];
        let stats =
            vec![ide_vcs::FileLineStats { path: "src/app/model.rs".into(), old_path: None, added: 3, removed: 1 }];
        let rows = file_rows(&files, &stats, true);
        assert!(rows[0].dir, "directories first");
        assert_eq!(rows[0].label, "src/app", "single-child chain merged into one label");
        let model = rows.iter().find(|r| r.label == "model.rs").unwrap();
        assert_eq!((model.added, model.removed), (3, 1));
        assert_eq!(rows.last().unwrap().label, "README.md", "files after dirs sorted by path");
        let flat = file_rows(&files, &stats, false);
        assert_eq!(flat[0].label, "README.md");
        assert!(!flat.iter().any(|r| r.dir));
        assert_eq!(flat.len(), 3);
    }

    #[test]
    fn w7_speed_search_subsequence_words() {
        let mut c = commit("abc123def", &[]);
        c.summary = "Fix the graph lanes".into();
        c.author = "Zoe".into();
        c.refs = vec!["main".into()];
        let text = row_search_text(&c);
        assert!(speed_match(&text, "gra ln"));
        assert!(speed_match(&text, "ZOE"));
        assert!(speed_match(&text, ""));
        assert!(!speed_match(&text, "gra ln zz"));
    }

    #[test]
    fn w7_reachable_and_neighbours() {
        let a = commit("aa", &["bb"]);
        let b = commit("bb", &["cc"]);
        let c = commit("cc", &[]);
        let commits = vec![a, b, c];
        assert_eq!(find_child(&commits, "bb").as_deref(), Some("aa"));
        assert_eq!(find_parent(&commits, "aa").as_deref(), Some("bb"));
        assert_eq!(find_parent(&commits, "cc"), None, "childless at the end: no loaded parent above");
        let ids: Vec<String> = commits.iter().map(|x| x.id.clone()).collect();
        assert_eq!(index_of(&ids, "bb"), Some(1));
        let g = graph_commits(&commits);
        let reach = reachable_from(&g, &["bb".to_string()]);
        assert_eq!(reach, ["bb".to_string(), "cc".to_string()].into_iter().collect::<HashSet<_>>());
    }

    #[test]
    fn w7_recent_label_joins_parts() {
        let mut f = LogFilters::default();
        assert_eq!(recent_label(&f), "All commits");
        f.branches = vec!["main".into()];
        f.text = "x".into();
        assert_eq!(recent_label(&f), "main \u{b7} x");
    }

    #[test]
    fn w7_has_filters_and_push_toggle() {
        assert!(!has_filters(&LogFilters::default()));
        let mut f = LogFilters::default();
        f.paths = vec!["p".into()];
        assert!(has_filters(&f));
        let mut v = vec!["a".to_string()];
        push_or_toggle(&mut v, "b");
        push_or_toggle(&mut v, "a");
        assert_eq!(v, vec!["b".to_string()]);
    }

    // ---- W7 close-out: one test per fixed assertion group (lead brief item 5) ----

    /// 07: the message filter MUST reach the engine query (text -> git --grep chain,
    /// history.rs:45-51), trimmed, blank = off; regex/case flags ride along. The run-5
    /// failure itself was harness-side (type step before focus), but this test is the
    /// wiring guarantee the brief demands.
    #[test]
    fn w7_fix07_text_filter_predicate_reaches_query() {
        let mut f = LogFilters::default();
        f.text = "  feat ure  ".into();
        let q = build_query(&f, &LogOptions::default(), None, &ide_core::settings::VcsSettings::default());
        assert_eq!(q.text.as_deref(), Some("feat ure"), "trimmed, inner spaces kept");
        f.text = "   ".into();
        assert_eq!(build_query(&f, &LogOptions::default(), None, &ide_core::settings::VcsSettings::default()).text, None, "blank text = no filter");
        f.text = "Fix".into();
        f.regex = true;
        f.match_case = true;
        let q = build_query(&f, &LogOptions::default(), None, &ide_core::settings::VcsSettings::default());
        assert_eq!(q.text.as_deref(), Some("Fix"));
        assert!(q.text_regex && q.text_match_case, "flag wiring for the engine TextFilter");
    }

    /// 08: dialog candidates come from the REAL listing (merge keeps the dir "/" suffix,
    /// drops .git/empty/dupes) and the picked path stays repo-relative on the way to the
    /// query. A Windows-absolute or extended-prefix form would break the literal pathspec
    /// (lessons 4.2/4.3), which is what 08.narrowed caught.
    #[test]
    fn w7_fix08_paths_candidates_and_relative_query() {
        let listed = vec!["src/".to_string(), "feature.py".to_string(), "README.md".to_string()];
        let merged = merge_path_candidates(
            &listed,
            &["docs/x.md".to_string(), "src/".to_string(), ".git".to_string(), String::new()],
        );
        assert_eq!(merged, vec!["README.md", "docs/x.md", "feature.py", "src/"], "sorted, deduped, .git/empty dropped");
        let mut f = LogFilters::default();
        f.paths = vec!["src/".into()];
        let q = build_query(&f, &LogOptions::default(), None, &ide_core::settings::VcsSettings::default());
        assert_eq!(q.paths.len(), 1);
        assert_eq!(q.paths[0].as_ref(), std::path::Path::new("src/"), "relative, forward slash");
        let shown = q.paths[0].to_string_lossy().replace('\\', "/");
        assert!(!shown.contains(':') && !shown.starts_with('/'), "never absolute");
    }

    /// 16: the Shift+Down range model — a plain pick anchors, then extend grows the
    /// selection contiguously over the page's ids (run-5 failed because the harness read a
    /// non-existent a11y attr; the state does reach the dump's accessibility tree).
    #[test]
    fn w7_fix16_shift_range_selection_model() {
        let ids: Vec<String> = (0..6).map(|i| format!("c{i}")).collect();
        let mut cursor = 0usize;
        let mut sel = Vec::new();
        let mut anchor = None;
        let mut lead = None;
        pick(&ids, &mut sel, &mut anchor, &mut lead, &ids[0], false, false);
        assert_eq!(sel.len(), 1);
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, 1, false, false);
        assert_eq!(sel, vec!["c1".to_string()]);
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, 1, true, false);
        assert_eq!(cursor, 2);
        assert_eq!(sel, vec!["c1".to_string(), "c2".to_string()], "range after Shift+Down");
        assert_eq!(lead.as_deref(), Some("c2"));
        key_move(&ids, &mut cursor, &mut sel, &mut anchor, &mut lead, 1, true, false);
        assert_eq!(sel, vec!["c1".to_string(), "c2".to_string(), "c3".to_string()], "anchor stable across extends");
    }

    /// 21: the miss notification is verbatim, byte-for-byte with the text-catalog key
    /// "'{rev}' was not found in the log" (zh.json:1772 translates it) and with
    /// historyActions.tsx:272's template.
    #[test]
    fn w7_fix21_miss_notify_text_verbatim() {
        assert_eq!(miss_notify_text("nosuchthing123"), "'nosuchthing123' was not found in the log");
        assert_eq!(miss_notify_text("v1.0"), "'v1.0' was not found in the log");
    }
}
#[cfg(test)]
mod tests_hf8 {
    use super::*;

    fn vcs(limit: bool, rows: u32) -> ide_core::settings::VcsSettings {
        ide_core::settings::VcsSettings { limit_history: limit, history_limit: rows, ..Default::default() }
    }

    #[test]
    fn hf8_history_limit_caps_scoped_pages_only() {
        let paged = ide_core::settings::VcsSettings::default();
        assert!(paged.limit_history, "ide-core default limitHistory ON (workflowSettings.ts:186)");
        assert_eq!(paged.history_limit, 1000, "default 1000 rows (workflowSettings.ts:187)");
        // Repository view (no path filters): NEVER capped by the reference rule.
        let f = LogFilters::default();
        assert_eq!(page_cap(&f, PAGE, &vcs(true, 10)), PAGE, "unscoped log keeps the full page");
        assert_eq!(build_query(&f, &LogOptions::default(), None, &vcs(true, 10)).limit, PAGE);
        // File/folder scope: min(PAGE, historyLimit).
        let mut fp = LogFilters::default();
        fp.path = Some("src/main.rs".into());
        assert_eq!(page_cap(&fp, PAGE, &vcs(true, 10)), 10, "limitHistory ON caps 300 -> 10");
        assert_eq!(page_cap(&fp, PAGE, &vcs(true, 5000)), PAGE, "cap above PAGE stays PAGE");
        assert_eq!(page_cap(&fp, PAGE, &vcs(false, 10)), PAGE, "limitHistory OFF ignores the rows field");
        let q = build_query(&fp, &LogOptions::default(), None, &vcs(true, 25));
        assert_eq!(q.limit, 25, "path-scoped first page rides vcs.historyLimit");
        // Degenerate stored 0: clamp to 1 (engine 0 = unbounded, reference floor 10).
        assert_eq!(page_cap(&fp, PAGE, &vcs(true, 0)), 1);
        // paths[] counts as scope too.
        let mut fm = LogFilters::default();
        fm.paths = vec!["src/".into()];
        assert_eq!(page_cap(&fm, PAGE, &vcs(true, 40)), 40, "paths[] is scoped as well");
    }
}
