//! V5 W11 (gap G15): the **Pull Requests** tool window — GitHub pull requests through the
//! `gh` CLI.
//!
//! Spec sources (read for this slice; `file:line` throughout the comments):
//! * `src/features/github/toolwindow/PullRequestsToolWindow.tsx:198-221` — the availability gate
//!   order (no availability → “Connecting to GitHub…”; `kind!=="ready"` → the four Unavailable
//!   panels; ready+connected → tabs; ready+connecting → “Connecting to GitHub…”; else the
//!   repository selector), and `:30-98` the verbatim Unavailable texts + buttons.
//! * `src/features/github/data/repository.ts:157-205` — auto-connect: one GitHub remote connects
//!   at once, several use the valid connection else the saved choice else the selector;
//!   `:81/:234` only a choice among several repositories is remembered.
//! * `src/features/github/list/ListPanel.tsx` + `PullRequestRow.tsx` + `list/model.ts` — the
//!   49px row (title, state tag, info line `#N · created {date}, by {author}`), the search field,
//!   Quick Filters, the six chips, the 70% paging rule, the list context menu.
//! * `src/features/github/data/model.ts:59-136` — the filter term tables (`is:open`,
//!   `review:none`, `sort:created-desc`, …) and `filterCount` / `sameSearch`.
//! * `src/features/github/create/*` — the New Pull Request tab: direction selector
//!   (`DirectionSelector.tsx:51-77`), commits/changes box (`ChangesPanel.tsx:24-92`), title +
//!   description (`CreatePanel.tsx:104-135`), the branch-check status line (:183-228) and the
//!   `Create Pull Request` option button (:230-263).
//! * `src-tauri/src/commands/github.rs:41-206` — the eleven `gh_*` commands the shell's engine
//!   facade mirrors one-for-one; `crates/ide-github` builds the argv and parses the JSON.
//! * `src/features/github/ui/prettyDate.ts:34-53` — the relative-date buckets.
//!
//! ## How faithful, and where it isn't
//!
//! The reference reaches GitHub through GraphQL (`api/requests.ts`, ~40 queries). This shell
//! reaches it through the JSON `ide-github` already builds (`gh pr list --json <LIST_FIELDS>`,
//! `gh pr view --json <VIEW_FIELDS>`, `gh repo view --json <REPO_FIELDS>`) — the same crate the
//! Tauri backend uses, so argv + parsing stay in one place (AGENTS.md “Git mutations always go
//! through one wrapper”). Consequences are registered as rows in coverage.md: the row fields that
//! only GraphQL carries (assignee/reviewer avatar stacks, unresolved-thread counter, the unread
//! dot, `mergeable`) are **STUB/DEFER**, not silently dropped, and the details pane is the
//! simplified one the slice asked for.
//!
//! ## Deviations (full text in %TEMP%\v5w11\coverage.md)
//! * **D-25** no `localStorage`: the per-project repository choice, the last search and the
//!   search history persist in `<config>/github.json` (the shell's own dir, lessons §4.13).
//! * **D-26** no `terminal.runCommand` action in this shell: “Run gh auth login” opens the gh
//!   auth docs with `Tx::open_url` and balloons the verbatim command to run.
//! * **D-27** `gh pr list --json` has no `assignees` / `reviewRequests` / `reviewThreads` /
//!   `mergeable` (they are GraphQL-only), so those row fields render nothing; `labels` and
//!   `reviewDecision` DO exist and are rendered.
//! * **D-28** the reference logs only `git` in the Console tab (`ops.ts` wraps the git CLI, not
//!   gh); this shell also logs each `gh …` command line it runs, so the checkout/create flow is
//!   observable in the W9 lane.
//! * **D-29** chips popups: the reference opens a `ChooserPopup` anchored to the chip. Kit
//!   overlays report rect 0 to headless input (W8/W10 finding), so each chip renders an **in-card
//!   listbox** right under the chip row (D-21 precedent, same fix as W10's g03 chain).

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit, TextInput};

use crate::app::{App, UiOps};
use crate::engine::Engine;
use crate::stash::{self, Kind as ConsoleKind};
use crate::worktree;
use crate::{icons, theme};

// ---------------------------------------------------------------------------
// The search value (src/features/github/data/model.ts:30-92)

/// `PrSearchState` (`data/model.ts:33`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchState {
    Open,
    Closed,
    Merged,
}

/// `PrSearchReviewState` (`data/model.ts:39-47`, seven options).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchReview {
    NoReview,
    Required,
    Approved,
    ChangesRequested,
    ReviewedByMe,
    NotReviewedByMe,
    AwaitingReview,
}

/// `PrSearchSort` (`data/model.ts:49-56`, six options).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchSort {
    Newest,
    Oldest,
    MostCommented,
    LeastCommented,
    RecentlyUpdated,
    LeastRecentlyUpdated,
}

/// `PrSearchValue` (`data/model.ts:30-59`): every field optional; the whole filter is the set of
/// present fields (`filterCount`, `sameSearch`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    pub query: Option<String>,
    pub state: Option<SearchState>,
    pub assignee: Option<String>,
    pub review_state: Option<SearchReview>,
    pub author: Option<String>,
    pub label: Option<String>,
    pub sort: Option<SearchSort>,
}

/// `DEFAULT_SEARCH` / `defaultFilter()` (`data/model.ts:62`, `list/model.ts:43`): the Quick Filter
/// “Open”, and the one value the history never keeps.
pub fn default_search() -> Search {
    Search { state: Some(SearchState::Open), ..Search::default() }
}

/// `SEARCH_KEYS.length` of the set fields, the text counting as one (`data/model.ts:86-88`).
pub fn filter_count(v: &Search) -> usize {
    [
        v.query.as_deref().filter(|s| !s.is_empty()).map(|_| ()),
        v.state.map(|_| ()),
        v.assignee.as_ref().filter(|s| !s.is_empty()).map(|_| ()),
        v.review_state.map(|_| ()),
        v.author.as_ref().filter(|s| !s.is_empty()).map(|_| ()),
        v.label.as_ref().filter(|s| !s.is_empty()).map(|_| ()),
        v.sort.map(|_| ()),
    ]
    .into_iter()
    .flatten()
    .count()
}

/// `sameSearch` (`data/model.ts:90-92`): equal on every search key.
pub fn same_search(a: &Search, b: &Search) -> bool {
    let eq = |x: &Option<String>, y: &Option<String>| x.as_deref().unwrap_or("") == y.as_deref().unwrap_or("");
    eq(&a.query, &b.query)
        && a.state == b.state
        && eq(&a.assignee, &b.assignee)
        && a.review_state == b.review_state
        && eq(&a.author, &b.author)
        && eq(&a.label, &b.label)
        && a.sort == b.sort
}

// The three term tables (data/model.ts:66-83), verbatim.
pub fn state_text(v: SearchState) -> &'static str {
    match v {
        SearchState::Open => "Open",
        SearchState::Closed => "Closed",
        SearchState::Merged => "Merged",
    }
}

fn state_term(v: SearchState) -> &'static str {
    match v {
        SearchState::Open => "is:open",
        SearchState::Closed => "is:closed",
        SearchState::Merged => "is:merged",
    }
}

pub fn review_text(v: SearchReview) -> &'static str {
    match v {
        SearchReview::NoReview => "No reviews",
        SearchReview::Required => "Review required",
        SearchReview::Approved => "Approved review",
        SearchReview::ChangesRequested => "Changes requested",
        SearchReview::ReviewedByMe => "Reviewed",
        SearchReview::NotReviewedByMe => "Not reviewed",
        SearchReview::AwaitingReview => "Awaiting review",
    }
}

/// The popup label when it differs from the chip text (`list/model.ts:65-73`, `OptionChip`
/// present `label ?? text` at :237).
pub fn review_label(v: SearchReview) -> &'static str {
    match v {
        SearchReview::ReviewedByMe => "Reviewed by you",
        SearchReview::NotReviewedByMe => "Not reviewed by you",
        SearchReview::AwaitingReview => "Awaiting review from you",
        _ => review_text(v),
    }
}

fn review_term(v: SearchReview) -> &'static str {
    match v {
        SearchReview::NoReview => "review:none",
        SearchReview::Required => "review:required",
        SearchReview::Approved => "review:approved",
        SearchReview::ChangesRequested => "review:changes-requested",
        SearchReview::ReviewedByMe => "reviewed-by:@me",
        SearchReview::NotReviewedByMe => "-reviewed-by:@me",
        SearchReview::AwaitingReview => "review-requested:@me",
    }
}

pub fn sort_text(v: SearchSort) -> &'static str {
    match v {
        SearchSort::Newest => "Newest",
        SearchSort::Oldest => "Oldest",
        SearchSort::MostCommented => "Most commented",
        SearchSort::LeastCommented => "Least commented",
        SearchSort::RecentlyUpdated => "Recently updated",
        SearchSort::LeastRecentlyUpdated => "Least recently updated",
    }
}

fn sort_term(v: SearchSort) -> &'static str {
    match v {
        SearchSort::Newest => "sort:created-desc",
        SearchSort::Oldest => "sort:created-asc",
        SearchSort::MostCommented => "sort:comments-desc",
        SearchSort::LeastCommented => "sort:comments-asc",
        SearchSort::RecentlyUpdated => "sort:updated-desc",
        SearchSort::LeastRecentlyUpdated => "sort:updated-asc",
    }
}

/// `searchTerms` (`data/model.ts:61-72`): the typed text is parenthesised so an `OR` cannot
/// escape the repository; `None` when nothing is set.
pub fn search_terms(v: &Search) -> Option<String> {
    let mut terms: Vec<String> = Vec::new();
    if let Some(text) = v.query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        terms.push(format!("({text})"));
    }
    if let Some(s) = v.state {
        terms.push(state_term(s).to_string());
    }
    if let Some(a) = v.assignee.as_deref().filter(|s| !s.is_empty()) {
        terms.push(format!("assignee:{a}"));
    }
    if let Some(r) = v.review_state {
        terms.push(review_term(r).to_string());
    }
    if let Some(a) = v.author.as_deref().filter(|s| !s.is_empty()) {
        terms.push(format!("author:{a}"));
    }
    if let Some(l) = v.label.as_deref().filter(|s| !s.is_empty()) {
        terms.push(format!("label:\"{l}\""));
    }
    if let Some(s) = v.sort {
        terms.push(sort_term(s).to_string());
    }
    (!terms.is_empty()).then(|| terms.join(" "))
}

/// `listSearchQuery` (`data/model.ts:75-78`): `type:pr repo:owner/name` + the terms.
pub fn list_search_query(owner: &str, name: &str, v: &Search) -> String {
    match search_terms(v) {
        Some(terms) => format!("type:pr repo:{owner}/{name} {terms}"),
        None => format!("type:pr repo:{owner}/{name}"),
    }
}

/// `searchHistoryText` (`list/model.ts:95-105`): only the set parts, in that order; rendered
/// VERBATIM in the history popup (behaviors row 1).
pub fn search_history_text(v: &Search) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(q) = v.query.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("\"{q}\""));
    }
    if let Some(s) = v.state {
        parts.push(format!("state:\"{}\"", state_text(s)));
    }
    if let Some(l) = v.label.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("label:{l}"));
    }
    if let Some(a) = v.assignee.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("assignee:{a}"));
    }
    if let Some(r) = v.review_state {
        parts.push(format!("reviewState:\"{}\"", review_text(r)));
    }
    if let Some(a) = v.author.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("author:{a}"));
    }
    if let Some(s) = v.sort {
        parts.push(format!("sort:\"{}\"", sort_text(s)));
    }
    parts.join(" ")
}

/// `quickFilters(login)` (`list/model.ts:33-40`), in menu order: id + title + filter.
pub fn quick_filters(login: &str) -> [(&'static str, &'static str, Search); 4] {
    [
        ("OPEN", "Open", Search { state: Some(SearchState::Open), ..Search::default() }),
        (
            "YOURS",
            "Your pull requests",
            Search { state: Some(SearchState::Open), author: Some(login.to_string()), ..Search::default() },
        ),
        (
            "ASSIGNED",
            "Assigned to you",
            Search { state: Some(SearchState::Open), assignee: Some(login.to_string()), ..Search::default() },
        ),
        (
            "REVIEW_REQUESTS",
            "Review requests",
            Search {
                state: Some(SearchState::Open),
                review_state: Some(SearchReview::AwaitingReview),
                ..Search::default()
            },
        ),
    ]
}

/// `pastThreshold` (`list/model.ts:206-209`): no scroll content counts as past.
pub fn past_threshold(scroll_top: f64, client_height: f64, scroll_height: f64) -> bool {
    if scroll_height <= 0.0 {
        return true;
    }
    (scroll_top + client_height) / scroll_height >= 0.7
}

/// `withQuery` (`list/model.ts:108-111`): empty text clears the field.
pub fn with_query(v: &Search, text: &str) -> Search {
    let mut next = v.clone();
    next.query = if text.is_empty() { None } else { Some(text.to_string()) };
    next
}

/// `withSearch` (`data/searchHistory.ts:26-34`): newest first, `MAX_HISTORY` 10, and never
/// a filter-free or default search.
pub const MAX_HISTORY: usize = 10;

pub fn with_search(history: &[Search], v: &Search) -> Vec<Search> {
    if filter_count(v) == 0 || same_search(v, &default_search()) {
        return history.to_vec();
    }
    let mut out: Vec<Search> = vec![v.clone()];
    out.extend(history.iter().filter(|h| !same_search(h, v)).cloned());
    out.truncate(MAX_HISTORY);
    out
}

// ---------------------------------------------------------------------------
// Remote parsing + repository names (src/features/github/data/model.ts:404-444)

/// A GitHub remote (`GHRemote`, `data/repository.ts:35-41`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhRemote {
    pub owner: String,
    pub name: String,
    /// The git remote name (`origin`).
    pub remote: String,
    pub url: String,
}

impl GhRemote {
    pub fn name_with_owner(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

/// `parseGitHubRemote` (`data/model.ts:417-423`): owner/name of a github.com URL over https,
/// ssh, git:// or the scp-like form; `None` otherwise. The reference uses one anchored regex;
/// the same shapes are recognised here without `regex` (the crate is in the deps, but the
/// grammar is short enough to keep in one readable function).
pub fn parse_github_remote(url: &str) -> Option<(String, String)> {
    let u = url.trim();
    if u.is_empty() {
        return None;
    }
    // Strip a scheme + optional user@.
    let rest = if let Some(i) = u.find("://") {
        let after = &u[i + 3..];
        after.rsplit('@').next().unwrap_or(after).to_string()
    } else {
        u.rsplit('@').next().unwrap_or(u).to_string()
    };
    // `host[:port][/:]owner/name.git`
    let split_at = rest.find(['/', ':'])?;
    let host = &rest[..split_at];
    let lower = host.to_ascii_lowercase();
    if lower != "github.com" && lower != "www.github.com" {
        return None;
    }
    let sep = rest.as_bytes()[split_at];
    let mut path = &rest[split_at + 1..];
    if sep == b':' {
        // `:22/owner/name` (an explicit port) vs the scp-like `:owner/name`.
        let head = path.split('/').next().unwrap_or(path);
        if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
            path = path.split_at(head.len()).1.strip_prefix('/')?;
        }
    }
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    if owner.is_empty() || name.is_empty() || name.contains('/') || owner.contains('/') {
        return None;
    }
    Some((owner.to_string(), name.to_string()))
}

/// `remoteOfRepository` (`data/model.ts:429-444`): the remote whose URL ends in `/owner/name` or
/// `:owner/name`, matched case-insensitively with the trailing `/` and `.git` dropped (this also
/// catches an SSH host alias gh can resolve).
pub fn remote_of_repository<'a>(remotes: &'a [GhRemote], owner: &str, name: &str) -> Option<&'a GhRemote> {
    let want = format!("{owner}/{name}").to_ascii_lowercase();
    remotes.iter().find(|r| {
        let mut url = r.url.trim().to_ascii_lowercase();
        while url.ends_with('/') {
            url.pop();
        }
        if let Some(stripped) = url.strip_suffix(".git") {
            url = stripped.to_string();
        }
        url.ends_with(&format!("/{want}")) || url.ends_with(&format!(":{want}"))
    })
}

/// `repositoryDisplayName` (`data/model.ts:407-414`): `name`, or `owner/name` when the owners
/// differ; `always` forces the owner (the selector's options).
pub fn repository_display_name(all: &[GhRemote], repo: &GhRemote, always: bool) -> String {
    let show_owner = always || (all.len() > 1 && all.iter().any(|r| !r.owner.eq(&all[0].owner)));
    if show_owner { repo.name_with_owner() } else { repo.name.clone() }
}

/// `githubRemotes` (`data/repository.ts:108-118`): the GitHub remotes, one per repository.
pub fn github_remotes(remotes: &[(String, String)]) -> Vec<GhRemote> {
    let mut out: Vec<GhRemote> = Vec::new();
    for (name, url) in remotes {
        if let Some((owner, repo)) = parse_github_remote(url) {
            if !out.iter().any(|o| o.owner.eq_ignore_ascii_case(&owner) && o.name.eq_ignore_ascii_case(&repo)) {
                out.push(GhRemote { owner, name: repo, remote: name.clone(), url: url.clone() });
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Row text + relative dates (ui/prettyDate.ts:34-53, list/model.ts:161-182,
// data/model.ts:269-273)

/// `stateTagText` (`data/model.ts:269-273`): MERGED, then CLOSED, then DRAFT; nothing for an
/// open non-draft pull request. In a merged/closed draft the STATE wins here.
pub fn state_tag_text(state: ide_github::PrState, is_draft: bool) -> Option<&'static str> {
    match state {
        ide_github::PrState::Merged => Some("MERGED"),
        ide_github::PrState::Closed => Some("CLOSED"),
        ide_github::PrState::Open => is_draft.then_some("DRAFT"),
    }
}

/// `reviewRequestState` (`details/model.ts:39-44`): a draft is DRAFT whatever its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewRequestState {
    Opened,
    Closed,
    Merged,
    Draft,
}

pub fn review_request_state(state: ide_github::PrState, is_draft: bool) -> ReviewRequestState {
    if is_draft {
        return ReviewRequestState::Draft;
    }
    match state {
        ide_github::PrState::Closed => ReviewRequestState::Closed,
        ide_github::PrState::Merged => ReviewRequestState::Merged,
        ide_github::PrState::Open => ReviewRequestState::Opened,
    }
}

/// The details header's pill: rendered only when `reviewRequestState != OPENED`, and a DRAFT is
/// passed to `StateTag` with `state=OPEN` (`DetailsPanel.tsx:144-150`) — the one place draft wins
/// over MERGED/CLOSED.
pub fn details_state_tag(state: ide_github::PrState, is_draft: bool) -> Option<&'static str> {
    match review_request_state(state, is_draft) {
        ReviewRequestState::Opened => None,
        ReviewRequestState::Draft => Some("DRAFT"),
        ReviewRequestState::Closed => Some("CLOSED"),
        ReviewRequestState::Merged => Some("MERGED"),
    }
}

/// The `--gh-tag-*` colours (ui/palette.css:4-5,31-32) are theme-fixed; the pill background.
pub const GH_TAG_BG_DARK: u32 = 0x43454a;
pub const GH_TAG_FG_DARK: u32 = 0x868a91;
pub const GH_TAG_BG_LIGHT: u32 = 0xdfe1e5;
pub const GH_TAG_FG_LIGHT: u32 = 0x6c707e;

/// `unresolvedCommentsTooltip` (`list/model.ts:173-176`), three arms.
pub fn unresolved_comments_tooltip(count: usize) -> String {
    match count {
        0 => "No unresolved comments".to_string(),
        1 => format!("{count} unresolved comment"),
        n => format!("{n} unresolved comments"),
    }
}

/// `infoLine` (`list/model.ts:179-182`): `#N · created {date}, by {author}` — without the
/// `, by …` part when the author is absent.
pub fn info_line(number: u32, date: &str, author: Option<&str>) -> String {
    let id = format!("#{number}");
    match author.filter(|a| !a.is_empty()) {
        Some(a) => format!("{id} · created {date}, by {a}"),
        None => format!("{id} · created {date}"),
    }
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Millis since the epoch of an ISO-8601 / RFC-3339 stamp (`2026-12-20T09:11:12Z`, also with an
/// offset or fractional seconds); `None` when unparseable — `prettyDate` returns "" for those
/// (`ui/prettyDate.ts:36`).
pub fn parse_iso_ms(s: &str) -> Option<f64> {
    let s = s.trim();
    let bytes = s.as_bytes();
    if bytes.len() < 20 || !(bytes[4] == b'-' && bytes[7] == b'-' && bytes[10] == b'T') {
        return None;
    }
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) {
        return None;
    }
    let mut days = days_from_civil(y, mo as u32, d as u32) as i64 * 86_400;
    days += h * 3600 + mi * 60 + sec;
    // Offset: Z, or ±HH:MM (fractional seconds ignored, they do not reach a minute).
    let tail = &s[19..];
    let offset_secs = if let Some(rest) = tail.strip_prefix('Z').or_else(|| tail.strip_prefix('z')) {
        let _ = rest;
        0
    } else if let Some(i) = tail.find(['+', '-']) {
        let sign = if tail.as_bytes()[i] == b'-' { -1 } else { 1 };
        let oh: i64 = tail[i + 1..].get(0..2)?.parse().ok()?;
        let om: i64 = tail[i + 1..].get(3..5).unwrap_or("0").parse().unwrap_or(0);
        -sign * (oh * 3600 + om * 60)
    } else {
        0
    };
    Some(((days + offset_secs) as f64) * 1000.0)
}

/// Howard Hinnant's `days_from_civil` (the same algorithm `log.rs` uses for its calendar math).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `prettyDate` (`ui/prettyDate.ts:34-53`): just now / 1 minute ago / N minutes ago / 1 hour ago /
/// N hours ago / yesterday / N days ago / `on {Mon D}` (`on {Mon D, yyyy}` across a year
/// boundary). `now_ms` is the caller's clock so the buckets stay testable.
///
/// Hotfix 11 split (per-site decision): the minute/hour/day arms are ELAPSED-DURATION math
/// on `delta = now - ms` — offset-invariant, so they stay verbatim (and `yesterday` /
/// `N days ago` are the reference's own 24 h-elapsed buckets, prettyDate.ts:49-51, NOT
/// calendar days). Only the ≥30-day `on {Mon D}` tail reads an absolute CALENDAR day, and
/// the reference resolves it with local getters (`getFullYear`, :21, `toLocaleDateString`,
/// :22-26) while the old code floored UTC days. So the tail now buckets on
/// `log::local_day_at(ms, offset)`; live wrappers use the single hf10 offset lane.
pub fn pretty_date(date_ms: f64, now_ms: f64) -> String {
    pretty_date_at(date_ms, now_ms, crate::log::local_offset_secs())
}

/// Offset-injected core (pure; the injection seam for tests — offset 0 = the UTC frame the
/// pre-hotfix fixtures pin).
pub fn pretty_date_at(date_ms: f64, now_ms: f64, offset_secs: i64) -> String {
    const MINUTE: f64 = 60_000.0;
    const HOUR: f64 = 60.0 * MINUTE;
    const DAY: f64 = 24.0 * HOUR;
    let delta = (now_ms - date_ms).max(0.0);
    if delta < MINUTE {
        return "just now".to_string();
    }
    if delta < HOUR {
        let n = (delta / MINUTE).floor() as i64;
        return if n == 1 { "1 minute ago".to_string() } else { format!("{n} minutes ago") };
    }
    if delta < DAY {
        let n = (delta / HOUR).floor() as i64;
        return if n == 1 { "1 hour ago".to_string() } else { format!("{n} hours ago") };
    }
    let days = (delta / DAY).floor() as i64;
    if days == 1 {
        return "yesterday".to_string();
    }
    if days < 30 {
        return format!("{days} days ago");
    }
    let (y, m, d) = civil_from_days(crate::log::local_day_at(date_ms, offset_secs));
    let (ny, _, _) = civil_from_days(crate::log::local_day_at(now_ms, offset_secs));
    // `toLocaleDateString(undefined, {month:'short',day:'numeric'})` in the en locale, plus the
    // year when it differs (:20-27).
    if y == ny {
        format!("on {} {}", MONTHS[(m as usize - 1).min(11)], d)
    } else {
        format!("on {} {}, {}", MONTHS[(m as usize - 1).min(11)], d, y)
    }
}

/// The row's date: `prettyDate(createdAt)` — empty for an unparseable stamp.
pub fn row_date(created_at: &str, now_ms: f64) -> String {
    row_date_at(created_at, now_ms, crate::log::local_offset_secs())
}

/// Offset-injected core (hf11 seam; the live panel path resolves the machine offset).
pub fn row_date_at(created_at: &str, now_ms: f64, offset_secs: i64) -> String {
    parse_iso_ms(created_at).map_or_else(String::new, |ms| pretty_date_at(ms, now_ms, offset_secs))
}

// ---------------------------------------------------------------------------
// The panel state

/// One inbox slot: `(job sequence, result)`, adopted by the poll lane (the W10 pattern).
pub type Inbox<T> = Arc<Mutex<Option<(u64, T)>>>;

/// The active content tab (`toolwindow/store.ts:14-22`: "list" | `pr:${number}` | "create").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    List,
    Details(u32),
    Create,
}

impl Tab {
    /// `tabId` (store.ts:22).
    pub fn id(self) -> String {
        match self {
            Tab::List => "list".to_string(),
            Tab::Details(n) => format!("pr:{n}"),
            Tab::Create => "create".to_string(),
        }
    }
}

/// Which chip's popup is open (`SearchPanel.tsx:128`: one `anchor` at a time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    State,
    Author,
    Label,
    Assignee,
    Review,
    Sort,
}

impl Chip {
    /// The chips' row order (`SearchPanel.tsx:346-384`).
    pub const ORDER: [Chip; 6] = [Chip::State, Chip::Author, Chip::Label, Chip::Assignee, Chip::Review, Chip::Sort];

    pub fn title(self) -> &'static str {
        match self {
            Chip::State => "State",
            Chip::Author => "Author",
            Chip::Label => "Label",
            Chip::Assignee => "Assignee",
            Chip::Review => "Review",
            Chip::Sort => "Sort",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Chip::State => "state",
            Chip::Author => "author",
            Chip::Label => "label",
            Chip::Assignee => "assignee",
            Chip::Review => "review",
            Chip::Sort => "sort",
        }
    }
}

/// A running cancellable gh operation (`data/local.ts:22`: `{title, line, request}`).
pub struct Busy {
    pub title: String,
    pub line: String,
    pub cancel: ide_core::CancellationToken,
    /// What to adopt when the job answers.
    pub kind: StreamKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamKind {
    Checkout(u32),
    Push { branch: String, remote: String, target: String },
    Create { base: String },
}

/// `BranchesCheckResult` (`create/model.ts:189-192`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    Loading,
    Error(String),
    NoChanges { base: String, head: String },
    AlreadyExists(u32),
    Ok,
}

/// `creation.kind` (`create/store.ts:79`, `CreatePanel.tsx:211-220`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Creation {
    Collecting,
    Pushing,
    Creating,
    Metadata,
    Created,
    Error(String),
}

impl Creation {
    /// The status line's text while it runs (nil for collecting / created / error).
    pub fn label(&self) -> Option<&'static str> {
        match self {
            Creation::Pushing => Some("Pushing a pull request branch"),
            Creation::Creating => Some("Creating a pull request"),
            Creation::Metadata => Some("Updating pull request fields"),
            _ => None,
        }
    }
}

/// The create-PR form (`create/store.ts:52-90`, the fields G15 rows 95-106 cover).
pub struct CreateForm {
    pub ready: bool,
    pub init_error: Option<String>,
    pub base: Option<String>,
    pub head: Option<String>,
    /// The base repo's remote branches, HEAD excluded, sorted (`DirectionSelector.tsx:65-77`).
    pub base_options: Vec<String>,
    /// Head options: (name, is_remote) — the Local then Remote sections (:130-194).
    pub head_options: Vec<(String, bool)>,
    pub base_menu: bool,
    pub head_menu: bool,
    pub title: TextEdit,
    /// What the shell last auto-filled (store.ts titleEdited: the field follows the commits/
    /// head until the USER types; text == auto_title means unedited).
    pub auto_title: String,
    pub description: TextEdit,
    pub draft: bool,
    pub check: Option<Check>,
    pub creation: Option<Creation>,
    /// The head branch is not on its remote at the same tip → it must be pushed first
    /// (`needsPush`, create/model.ts:171-175).
    pub needs_push: bool,
    /// The head has no push target yet → the New Remote Branch dialog (`RemoteBranchDialog.tsx`).
    pub push_dialog: Option<TextEdit>,
    /// Commits in `base..head` (short id, subject) — drives `generateTitle`.
    pub commits: Vec<(String, String)>,
    /// A commit selected in the picker (`ChangesPanel.tsx:112-132`); -1 = all.
    pub commit_index: i32,
    pub details_open: bool,
}

impl CreateForm {
    fn blank() -> Self {
        Self {
            ready: false,
            init_error: None,
            base: None,
            head: None,
            base_options: Vec::new(),
            head_options: Vec::new(),
            base_menu: false,
            head_menu: false,
            title: TextEdit::default(),
            auto_title: String::new(),
            description: TextEdit::default(),
            draft: false,
            check: None,
            creation: None,
            needs_push: false,
            push_dialog: None,
            commits: Vec::new(),
            commit_index: -1,
            details_open: false,
        }
    }
}

/// The `#N` details pane model (`gh pr view` → `PullRequestDetails`).
pub struct Details {
    pub number: u32,
    pub title: String,
    pub state: ide_github::PrState,
    pub is_draft: bool,
    pub author: String,
    pub body: String,
    pub base_ref: String,
    pub head_ref: String,
    pub url: String,
    pub labels: Vec<(String, String)>,
    pub review_decision: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// (path, changeType, +, -) (`PrFile`).
    pub files: Vec<(String, String, u32, u32)>,
    pub commits: usize,
    pub mergeable: String,
    pub assignees: Vec<String>,
    pub reviewers: Vec<(String, String)>,
    pub checks: Vec<(String, &'static str, Option<String>)>,
}

/// Everything the window remembers per project (the three localStorage keys of
/// `data/repository.ts:81` + `data/searchHistory.ts:10-11`, folded into one file — D-25).
#[derive(Clone, Debug, Default)]
pub struct Persist {
    /// owner/name chosen among several GitHub remotes.
    pub repository: Option<String>,
    pub history: Vec<Search>,
}

/// The JSON key names of `PrSearchValue` (`data/model.ts:95-112`).
pub fn search_to_value(v: &Search) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    if let Some(q) = v.query.as_deref().filter(|s| !s.is_empty()) {
        m.insert("searchQuery".into(), q.into());
    }
    if let Some(s) = v.state {
        m.insert("state".into(), ["OPEN", "CLOSED", "MERGED"][s as usize].into());
    }
    if let Some(a) = v.assignee.as_deref().filter(|s| !s.is_empty()) {
        m.insert("assignee".into(), a.into());
    }
    if let Some(r) = v.review_state {
        m.insert("reviewState".into(), review_keys()[r as usize].into());
    }
    if let Some(a) = v.author.as_deref().filter(|s| !s.is_empty()) {
        m.insert("author".into(), a.into());
    }
    if let Some(l) = v.label.as_deref().filter(|s| !s.is_empty()) {
        m.insert("label".into(), l.into());
    }
    if let Some(s) = v.sort {
        m.insert("sort".into(), sort_keys()[s as usize].into());
    }
    serde_json::Value::Object(m)
}

pub fn review_keys() -> [&'static str; 7] {
    [
        "NO_REVIEW",
        "REQUIRED",
        "APPROVED",
        "CHANGES_REQUESTED",
        "REVIEWED_BY_ME",
        "NOT_REVIEWED_BY_ME",
        "AWAITING_REVIEW",
    ]
}

pub fn sort_keys() -> [&'static str; 6] {
    ["NEWEST", "OLDEST", "MOST_COMMENTED", "LEAST_COMMENTED", "RECENTLY_UPDATED", "LEAST_RECENTLY_UPDATED"]
}

/// `normalizeSearch` (`data/model.ts:95-112`): unknown or empty fields drop out.
pub fn search_from_value(v: &serde_json::Value) -> Option<Search> {
    let obj = v.as_object()?;
    let str = |k: &str| obj.get(k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
    let state = match str("state").as_deref() {
        Some("OPEN") => Some(SearchState::Open),
        Some("CLOSED") => Some(SearchState::Closed),
        Some("MERGED") => Some(SearchState::Merged),
        _ => None,
    };
    let review_state = review_keys().iter().position(|k| Some(*k) == str("reviewState").as_deref()).map(|i| match i {
        0 => SearchReview::NoReview,
        1 => SearchReview::Required,
        2 => SearchReview::Approved,
        3 => SearchReview::ChangesRequested,
        4 => SearchReview::ReviewedByMe,
        5 => SearchReview::NotReviewedByMe,
        _ => SearchReview::AwaitingReview,
    });
    let sort = sort_keys().iter().position(|k| Some(*k) == str("sort").as_deref()).map(|i| match i {
        0 => SearchSort::Newest,
        1 => SearchSort::Oldest,
        2 => SearchSort::MostCommented,
        3 => SearchSort::LeastCommented,
        4 => SearchSort::RecentlyUpdated,
        _ => SearchSort::LeastRecentlyUpdated,
    });
    Some(Search {
        query: str("searchQuery"),
        state,
        assignee: str("assignee"),
        review_state,
        author: str("author"),
        label: str("label"),
        sort,
    })
}

/// The Pull Requests tool window's state.
/// GithubSettingsPage.tsx:9-19: the single review-diff option, applied at once.
/// The reference persists it in localStorage openidea.github.reviewDiff.v1; the shell
/// keeps the same top-level shape in <config>/github.json (D-25 family).
#[derive(Clone, Copy, Debug)]
pub struct ReviewDiff {
    pub auto_mark_viewed: bool,
}

impl Default for ReviewDiff {
    fn default() -> Self {
        Self { auto_mark_viewed: false }
    }
}

pub struct Panel {
    // --- the availability gate (data/repository.ts:53-78) ---
    pub availability: Option<ide_github::GhAvailability>,
    pub checking: bool,
    pub remotes: Vec<GhRemote>,
    /// gh's own choice (`defaultRemote`, preselected in the selector, :107-109).
    pub default_repo: Option<(String, String)>,
    pub connection: bool,
    pub connecting: bool,
    pub connection_error: Option<String>,
    // --- the connection ---
    pub owner: String,
    pub name: String,
    pub login: String,
    pub default_branch: Option<String>,
    pub repo_url: String,
    pub viewer_permission: String,
    /// `revision` (`dataReloadSignal`): bumped on every change so the view repaints.
    pub rev: u64,
    /// Whether the window was visible last poll (the auto-refresh-on-show edge, :172-175).
    pub shown_last: bool,
    pub project_key: String,
    pub persist: Persist,
    pub loaded_persist: bool,

    // --- tabs (toolwindow/store.ts:14-22) ---
    pub tab: Tab,
    pub open_prs: Vec<u32>,

    // --- the list tab ---
    pub search: Search,
    /// The field's un-applied text (Enter applies it, SearchPanel.tsx:71-75). A kit
    /// `TextInput` needs a TextEdit, so the field is one (its `.text` is the string).
    pub typed: TextEdit,
    pub items: Vec<ide_github::PullRequestSummary>,
    pub loading: bool,
    pub loaded: bool,
    pub error: Option<String>,
    pub has_more: bool,
    pub page: u32,
    pub list_selection: Option<u32>,
    pub chip_menu: Option<Chip>,
    /// The selector's options list is open (the kit has no `<select>`; D-21 in-card list).
    pub filter_menu: bool,
    pub quick_menu: bool,
    pub history_menu: bool,

    // --- the details tab ---
    pub details: Option<Details>,
    pub details_error: Option<String>,

    // --- the create tab ---
    pub create: Option<CreateForm>,
    pub create_seq: u64,
    /// `github.createPullRequest` pressed while still connecting: `openCreatePullRequest` opens
    /// the tab only after the connection lands (toolwindow/open.ts:33-35).
    pub pending_create: bool,
    /// Same rule for `github.openInBrowser` (runtime.ts:52-57:
    /// `showPullRequests(false)` first, then the connection's repository URL).
    pub pending_open: bool,
    /// Same rule for `github.checkoutPullRequest` (runtime.ts:47-51:
    /// `showPullRequests(false)` first; nothing runs while not connected).
    pub pending_checkout: bool,
    /// URL to open once the connection lands (the Tx is not in scope there; the
    /// poll drains this into the next view dispatch via app-level open).
    pub pending_open_url: Option<String>,

    // --- the checkout-number dialog (ui/dialogs.tsx:92-132) ---
    pub checkout_dialog: Option<TextEdit>,

    // --- W13 (g20 vcs.github): openidea.github.reviewDiff.v1 autoMarkViewed ---
    pub review: ReviewDiff,

    // --- the busy banner ---
    pub busy: Option<Busy>,
    pub progress_lines: Arc<Mutex<Vec<String>>>,

    // --- jobs ---
    pub job_seq: u64,
    pub avail_inbox: Inbox<Result<(ide_github::GhAvailability, Vec<(String, String)>), String>>,
    pub list_inbox: Inbox<Result<(u32, Vec<ide_github::PullRequestSummary>), String>>,
    pub view_inbox: Inbox<Result<(u32, ide_github::PullRequestDetails), String>>,
    pub stream_inbox: Inbox<Result<String, String>>,
}

impl Panel {
    pub fn new() -> Self {
        Self {
            availability: None,
            checking: false,
            remotes: Vec::new(),
            default_repo: None,
            connection: false,
            connecting: false,
            connection_error: None,
            owner: String::new(),
            name: String::new(),
            login: String::new(),
            default_branch: None,
            repo_url: String::new(),
            viewer_permission: String::new(),
            rev: 0,
            shown_last: false,
            project_key: String::new(),
            persist: Persist::default(),
            loaded_persist: false,
            review: ReviewDiff::default(),
            tab: Tab::List,
            open_prs: Vec::new(),
            search: default_search(),
            typed: TextEdit::default(),
            items: Vec::new(),
            loading: false,
            loaded: false,
            error: None,
            has_more: false,
            page: 0,
            list_selection: None,
            chip_menu: None,
            filter_menu: false,
            quick_menu: false,
            history_menu: false,
            details: None,
            details_error: None,
            create: None,
            create_seq: 0,
            pending_create: false,
            pending_checkout: false,
            pending_open: false,
            pending_open_url: None,
            checkout_dialog: None,
            busy: None,
            progress_lines: Arc::new(Mutex::new(Vec::new())),
            job_seq: 0,
            avail_inbox: Arc::new(Mutex::new(None)),
            list_inbox: Arc::new(Mutex::new(None)),
            view_inbox: Arc::new(Mutex::new(None)),
            stream_inbox: Arc::new(Mutex::new(None)),
        }
    }

    /// `nameWithOwner(connection.coordinates)`.
    pub fn name_with_owner(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    /// `repositoryDisplayName(remotes, coordinates)` — the list tab's label (:254).
    pub fn display_name(&self) -> String {
        if self.remotes.is_empty() {
            return self.name.clone();
        }
        let me =
            GhRemote { owner: self.owner.clone(), name: self.name.clone(), remote: String::new(), url: String::new() };
        repository_display_name(&self.remotes, &me, false)
    }

    /// The tab bar's ids: list first, then the open PRs, then create when open (:243-265).
    pub fn tab_ids(&self) -> Vec<String> {
        let mut v = vec!["list".to_string()];
        v.extend(self.open_prs.iter().map(|n| format!("pr:{n}")));
        if self.tab == Tab::Create {
            v.push("create".to_string());
        }
        v
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Persistence (D-25: `<config>/github.json` instead of localStorage)

/// Reads `<config>/github.json` → `{"projects": {"<root>": {…}}}`.
fn read_persist(file: &std::path::Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("projects").and_then(|p| p.as_object()).cloned())
        .unwrap_or_default()
}

/// Loads the project's record (the window's first mount).
pub fn load_persist(s: &mut App) {
    // W13: the reviewDiff flag is app-global (localStorage in the reference): read it
    // once from the same file regardless of the per-project record below.
    {
        let file = s.engine.config_dir().join("github.json");
        if let Ok(text) = std::fs::read_to_string(&file) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(on) = v.get("reviewDiff").and_then(|d| d.get("autoMarkViewed")).and_then(|x| x.as_bool()) {
                    s.github_panel.review.auto_mark_viewed = on;
                }
            }
        }
    }
    let key = s.root_path.clone();
    let p = &mut s.github_panel;
    p.project_key = key.clone();
    if p.loaded_persist {
        return;
    }
    p.loaded_persist = true;
    let file = s.engine.config_dir().join("github.json");
    let Some(entry) = read_persist(&file).get(&key).cloned() else { return };
    let mut rec = Persist::default();
    rec.repository = entry.get("repository").and_then(|x| x.as_str()).map(str::to_string);
    rec.history = entry
        .get("history")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(search_from_value).collect())
        .unwrap_or_default();
    s.github_panel.persist = rec;
}

/// Saves the project's record (`saveSelection` + `rememberSearch`; the last search is the live
/// `panel.search`, so it needs no separate slot).
pub fn save_persist(s: &App) {
    let p = &s.github_panel;
    if p.project_key.is_empty() {
        return;
    }
    let file = s.engine.config_dir().join("github.json");
    let mut projects = read_persist(&file);
    projects.insert(
        p.project_key.clone(),
        serde_json::json!({
            "repository": p.persist.repository,
            "lastSearch": search_to_value(&p.search),
            "history": p.persist.history.iter().map(search_to_value).collect::<Vec<_>>(),
        }),
    );
    let body = serde_json::json!({
        "projects": projects,
        "reviewDiff": { "autoMarkViewed": p.review.auto_mark_viewed },
    });
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // The reference swallows localStorage failures (data/searchHistory.ts:28-31); so do we.
    let _ = std::fs::write(&file, serde_json::to_string_pretty(&body).unwrap_or_default());
}

/// The GitHub settings page's checkbox: flips autoMarkViewed and persists immediately
/// (GithubSettingsPage.tsx setReviewDiffSettings — no staging, no Apply).
pub fn toggle_mark_viewed(s: &mut App) {
    set_review_mark_viewed(s, !s.github_panel.review.auto_mark_viewed);
}

/// setReviewDiffSettings({autoMarkViewed}) + the github.json write (D-25/D-64).
pub fn set_review_mark_viewed(s: &mut App, on: bool) {
    s.github_panel.review.auto_mark_viewed = on;
    save_persist(s);
}

// ---------------------------------------------------------------------------
// The gh jobs (the src-tauri commands run off the UI thread)

/// An `Engine` bound to the shell's own config dir + the project root, for a job thread (the
/// W10 `spawn_remove` pattern).
fn gh_job(s: &App) -> (Engine, std::path::PathBuf) {
    (
        Engine::new(s.engine.config_dir().to_path_buf()),
        std::path::PathBuf::from(s.root_path.replace('/', std::path::MAIN_SEPARATOR_STR)),
    )
}

/// `PR_PAGE_SIZE = 50` (`api/requests.ts:40`). `gh pr list` has no cursor, so page n+1 asks for
/// `(n+1) * 50` rows and the tail is taken (the same 50-row pages, D-27 lineage).
pub const PR_PAGE_SIZE: u32 = 50;

/// Maps the panel filter onto `PrListQuery` (`lib.rs:139-149`): the state goes to `--state`, the
/// rest become `--search` terms in the reference's order (`data/model.ts:61-72`).
pub fn list_query(v: &Search, limit: u32) -> ide_github::PrListQuery {
    let mut terms: Vec<String> = Vec::new();
    if let Some(q) = v.query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        terms.push(format!("({q})"));
    }
    if let Some(a) = v.assignee.as_deref().filter(|s| !s.is_empty()) {
        terms.push(format!("assignee:{a}"));
    }
    if let Some(r) = v.review_state {
        terms.push(review_term(r).to_string());
    }
    if let Some(a) = v.author.as_deref().filter(|s| !s.is_empty()) {
        terms.push(format!("author:{a}"));
    }
    if let Some(l) = v.label.as_deref().filter(|s| !s.is_empty()) {
        terms.push(format!("label:\"{l}\""));
    }
    if let Some(s) = v.sort {
        terms.push(sort_term(s).to_string());
    }
    ide_github::PrListQuery {
        state: match v.state {
            Some(SearchState::Open) => ide_github::PrStateFilter::Open,
            Some(SearchState::Closed) => ide_github::PrStateFilter::Closed,
            Some(SearchState::Merged) => ide_github::PrStateFilter::Merged,
            // An empty filter sends no state term (searchTerms None, data/model.ts:61-72) — the
            // gh equivalent is `--state all`.
            None => ide_github::PrStateFilter::All,
        },
        author_me: false,
        review_requested: false,
        assignee_me: false,
        search: terms.join(" "),
        limit: limit.max(1),
    }
}

/// `refreshConnection()` (`data/repository.ts:157-205`): the remotes and gh's answer, off the UI
/// thread (the reference awaits `vcsRemotes` + `ghAvailability`).
pub fn refresh_connection(s: &mut App) {
    load_persist(s);
    if !s.engine.is_git() {
        let p = &mut s.github_panel;
        p.availability = None;
        p.connection = false;
        p.checking = false;
        p.rev += 1;
        return;
    }
    let (seq, inbox) = {
        let p = &mut s.github_panel;
        p.checking = true;
        p.rev += 1;
        p.job_seq += 1;
        (p.job_seq, p.avail_inbox.clone())
    };
    let (mut engine, root) = gh_job(s);
    let pending = s.git_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let result = engine.open_project(&root).and_then(|()| {
            let remotes: Vec<(String, String)> =
                engine.vcs_remotes().unwrap_or_default().into_iter().map(|r| (r.name, r.url)).collect();
            engine.gh_availability().map(|a| (a, remotes))
        });
        if let Ok(mut g) = inbox.lock() {
            *g = Some((seq, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// `connect()` (`data/repository.ts:213-244`). The coordinates come from gh's own
/// `availability.repo` (`gh repo view`), so the reference's extra `findRepository` round trip is
/// the same data (D-27); `remember` follows :203 (only a choice among several is stored).
fn connect_to(s: &mut App, owner: &str, name: &str, remember: bool) {
    // `initialSearch()` (data/searchHistory.ts:67-69): the project's last search, else every open PR.
    let last = read_persist(&s.engine.config_dir().join("github.json"))
        .get(&s.github_panel.project_key)
        .cloned()
        .and_then(|e| e.get("lastSearch").cloned())
        .and_then(|v| search_from_value(&v));
    {
        let p = &mut s.github_panel;
        p.owner = owner.to_string();
        p.name = name.to_string();
        p.connection = true;
        p.connecting = false;
        p.connection_error = None;
        p.tab = Tab::List;
        if remember {
            p.persist.repository = Some(format!("{owner}/{name}"));
        }
        p.search = last.unwrap_or_else(default_search);
        p.typed = TextEdit::new(p.search.query.clone().unwrap_or_default());
        p.rev += 1;
    }
    save_persist(s);
    reload_list(s);
    // Queued `github.createPullRequest` / `github.checkoutPullRequest` (both await the
    // connection, toolwindow/open.ts:33-35 + runtime.ts:48).
    if s.github_panel.pending_create {
        open_create(s);
    } else if s.github_panel.tab == Tab::Create {
        // The tab was open while the connection was still landing: re-run initCreate now
        // (the reference's CreatePanel subscribes to the repository store, store.ts:51-56).
        init_create(s);
    }
    if s.github_panel.pending_open {
        s.github_panel.pending_open = false;
        let url = s.github_panel.repo_url.clone();
        if !url.is_empty() {
            s.github_panel.pending_open_url = Some(url);
        }
    }
    if s.github_panel.pending_checkout {
        s.github_panel.pending_checkout = false;
        let n = s.github_panel.tab.clone_details().or(s.github_panel.list_selection);
        match n {
            Some(n) => {
                checkout_pr(s, n);
            }
            None => {
                s.github_panel.checkout_dialog = Some(TextEdit::default());
                s.github_panel.rev += 1;
            }
        }
    }
}

/// `disconnect({forget})` (`data/repository.ts:247-254`).
pub fn disconnect(s: &mut App, forget: bool) {
    let p = &mut s.github_panel;
    if forget {
        p.persist.repository = None;
    }
    p.connection = false;
    p.connecting = false;
    p.details = None;
    p.details_error = None;
    p.create = None;
    p.open_prs.clear();
    p.tab = Tab::List;
    p.items.clear();
    p.loaded = false;
    p.pending_create = false;
    p.rev += 1;
    if forget {
        save_persist(s);
    }
}

/// The list job (`data/list.ts:79-89` + `commands.ghPrList`).
pub fn load_page(s: &mut App, page: u32) {
    let (seq, inbox) = {
        let p = &mut s.github_panel;
        if !p.connection || p.loading {
            return;
        }
        p.loading = true;
        p.error = None;
        p.rev += 1;
        p.job_seq += 1;
        (p.job_seq, p.list_inbox.clone())
    };
    let (mut engine, root) = gh_job(s);
    let q = list_query(&s.github_panel.search, (page + 1) * PR_PAGE_SIZE);
    let argv: Vec<String> = crate::engine::list_args(&q);
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    // D-28: the reference logs only git in the Console tab; the shell logs its gh lines too.
    stash::log_console(&s.console_log, ConsoleKind::Cmd, &format!("gh {}", refs.join(" ")));
    let pending = s.git_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let result = engine.open_project(&root).and_then(|()| engine.gh_pr_list(&q)).map(|items| (page, items));
        if let Ok(mut g) = inbox.lock() {
            *g = Some((seq, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// `reloadList()` (`data/list.ts:86-89`): restart from page one, keep the rows visible.
pub fn reload_list(s: &mut App) {
    let p = &mut s.github_panel;
    p.page = 0;
    p.has_more = false;
    load_page(s, 0);
}

/// `loadMore()` (`data/list.ts:79-83`), gated by `pastThreshold` (list/model.ts:206).
pub fn load_more(s: &mut App) {
    let page = {
        let p = &mut s.github_panel;
        if p.loading || !p.has_more {
            return;
        }
        p.page += 1;
        p.page
    };
    load_page(s, page);
}

/// `openPullRequest(number)` (`toolwindow/open.ts:22-30`): open the `#N` tab, load details.
pub fn open_pull_request(s: &mut App, number: u32) {
    {
        let p = &mut s.github_panel;
        if !p.open_prs.contains(&number) {
            p.open_prs.push(number);
        }
        p.tab = Tab::Details(number);
        p.list_selection = Some(number);
        p.chip_menu = None;
        p.quick_menu = false;
        p.history_menu = false;
        p.rev += 1;
    }
    view_pull_request(s, number);
}

/// `closeTab(id)` (`toolwindow/store.ts:31-40`): the list tab is not closable (:226).
pub fn close_tab(s: &mut App, id: &str) {
    let p = &mut s.github_panel;
    if id == "list" {
        return;
    }
    if id == "create" {
        p.tab = Tab::List;
        p.create = None;
    } else if let Some(n) = id.strip_prefix("pr:") {
        let n: u32 = n.parse().unwrap_or(0);
        p.open_prs.retain(|x| *x != n);
        if p.tab == Tab::Details(n) {
            p.tab = Tab::List;
            p.details = None;
        }
    }
    p.rev += 1;
}

pub fn view_pull_request(s: &mut App, number: u32) {
    let (seq, inbox) = {
        let p = &mut s.github_panel;
        if !p.connection {
            return;
        }
        p.details_error = None;
        p.rev += 1;
        p.job_seq += 1;
        (p.job_seq, p.view_inbox.clone())
    };
    let (mut engine, root) = gh_job(s);
    let argv = ["pr", "view", &number.to_string(), "--json", ide_github::VIEW_FIELDS];
    stash::log_console(&s.console_log, ConsoleKind::Cmd, &format!("gh {}", argv.join(" ")));
    let pending = s.git_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let result = engine.open_project(&root).and_then(|()| engine.gh_pr_view(number)).map(|d| (number, d));
        if let Ok(mut g) = inbox.lock() {
            *g = Some((seq, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// `checkoutPullRequest(number)` (`data/local.ts:70-85`): the banner + `gh pr checkout`, then the
/// VcsChanged follow-up the reference emits in the command (`github.rs:112`).
pub const GH_BUSY_INFO: &str = "Another GitHub operation is still running";

pub fn checkout_pr(s: &mut App, number: u32) -> bool {
    if s.github_panel.busy.is_some() {
        // withBusy's guard (data/local.ts:34-42): an info balloon, and nothing starts.
        crate::app::notify(s, GH_BUSY_INFO);
        return false;
    }
    let title = format!("Checking out #{number}\u{2026}");
    start_stream(s, &title, StreamKind::Checkout(number), None);
    true
}

/// The single streaming slot: `on_output` lines land in `progress_lines` for the banner
/// (`useGhBusy`'s `line` = the last one, data/local.ts:45).
fn start_stream(s: &mut App, title: &str, kind: StreamKind, pr: Option<ide_github::CreatePullRequest>) {
    let (seq, inbox, cancel, lines) = {
        let p = &mut s.github_panel;
        p.job_seq += 1;
        (p.job_seq, p.stream_inbox.clone(), ide_core::CancellationToken::new(), Arc::clone(&p.progress_lines))
    };
    if let Ok(mut g) = lines.lock() {
        g.clear();
    }
    let console = s.console_log.clone();
    let (mut engine, root) = gh_job(s);
    let label = match &kind {
        StreamKind::Checkout(n) => format!("gh pr checkout {n}"),
        StreamKind::Create { .. } => {
            let p = pr.as_ref().expect("create carries its form");
            let mut a = vec!["gh pr create".to_string(), format!("--title {}", p.title), format!("--base {}", p.base)];
            if p.draft {
                a.push("--draft".into());
            }
            a.join(" ")
        }
        StreamKind::Push { branch, remote, target } => format!("git push {remote} {branch}:{target} --set-upstream"),
    };
    stash::log_console(&console, ConsoleKind::Cmd, &label);
    let pending = s.git_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    // The banner shows from this frame on (`useGhBusy.setState({busy})` before the await,
    // data/local.ts:46).
    s.github_panel.busy =
        Some(Busy { title: title.to_string(), line: String::new(), cancel: cancel.clone(), kind: kind.clone() });
    s.github_panel.rev += 1;
    let shared = Arc::clone(&lines);
    std::thread::spawn(move || {
        let opened = engine.open_project(&root);
        let on = {
            let sink = Arc::clone(&shared);
            let con = console.clone();
            move |line: String| {
                if !line.trim().is_empty() {
                    if let Ok(mut g) = sink.lock() {
                        g.push(line.clone());
                    }
                    stash::log_console(&con, ConsoleKind::Out, &line);
                }
            }
        };
        let result: Result<String, String> = match opened {
            Err(e) => Err(e),
            Ok(()) => match &kind {
                StreamKind::Checkout(n) => engine.gh_pr_checkout(*n, &cancel, &on).map(|()| String::new()),
                StreamKind::Push { branch, remote, target } => {
                    engine.vcs_push_branch(branch, remote, target, &cancel, &on).map(|()| String::new())
                }
                StreamKind::Create { .. } => {
                    let p = pr.as_ref().expect("create carries its form");
                    engine.gh_pr_create(p, &cancel, &on)
                }
            },
        };
        if let Ok(mut g) = inbox.lock() {
            *g = Some((seq, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// The banner's Cancel (`PullRequestsToolWindow.tsx:143` → `cancelBusy`, data/local.ts:64-67).
pub fn cancel_busy(s: &mut App) {
    if let Some(b) = s.github_panel.busy.as_ref() {
        b.cancel.cancel();
    }
}

// ---------------------------------------------------------------------------
// Poll: adopt the job answers (app::poll_all lane)

/// Adopts gh job results. Returns true when the view changed.
pub fn github_poll(s: &mut App) -> bool {
    let mut dirty = false;
    // The window's mount effect (PullRequestsToolWindow.tsx:203-205): refresh once while
    // availability is still null; auto-refresh on show (:172-175) reloads the list when the
    // window becomes visible again after having loaded.
    let visible = s.route == crate::app::Route::Workbench && s.engine.is_git() && s.tw.is_visible("pullRequests");
    if visible {
        let want_refresh = s.github_panel.availability.is_none() && !s.github_panel.checking;
        let want_reload =
            s.github_panel.connection && s.github_panel.loaded && !s.github_panel.loading && !s.github_panel.shown_last;
        if want_refresh {
            refresh_connection(s);
            dirty = true;
        } else if want_reload {
            reload_list(s);
            dirty = true;
        }
    }
    s.github_panel.shown_last = visible;

    // --- availability (+ auto-connect, data/repository.ts:193-204) ---
    let avail_result = s.github_panel.avail_inbox.lock().ok().and_then(|mut g| g.take());
    if let Some((_seq, result)) = avail_result {
        dirty = true;
        let mut connect_target: Option<(String, String, bool)> = None;
        let mut not_ready = false;
        {
            let p = &mut s.github_panel;
            p.checking = false;
            match result {
                Err(e) => {
                    // gh_availability itself errored: the reference maps that to {kind: "error"}
                    // (repository.ts:176).
                    p.availability = Some(ide_github::GhAvailability::Error { message: e });
                    p.connection = false;
                }
                Ok((availability, raw_remotes)) => {
                    let mut remotes = github_remotes(&raw_remotes);
                    // gh's own repository is always a selector option, even when no remote URL
                    // spelled it out (repository.ts:182-192 unshifts it).
                    if let ide_github::GhAvailability::Ready { repo, login } = &availability {
                        let (owner, name) =
                            repo.name_with_owner.split_once('/').unwrap_or((repo.name_with_owner.as_str(), ""));
                        let known = remotes
                            .iter()
                            .any(|r| r.owner.eq_ignore_ascii_case(owner) && r.name.eq_ignore_ascii_case(name));
                        if !known {
                            let own = raw_remotes.iter().find(|(_, url)| {
                                let u = url.trim().to_ascii_lowercase();
                                u.ends_with(&format!("/{owner}/{name}"))
                                    || u.ends_with(&format!("/{owner}/{name}.git"))
                                    || u.ends_with(&format!(":{owner}/{name}"))
                                    || u.ends_with(&format!(":{owner}/{name}.git"))
                            });
                            remotes.insert(
                                0,
                                GhRemote {
                                    owner: owner.to_string(),
                                    name: name.to_string(),
                                    remote: own.map(|(n, _)| n.clone()).unwrap_or_default(),
                                    url: own.map(|(_, u)| u.clone()).unwrap_or_else(|| repo.url.clone()),
                                },
                            );
                        }
                        p.default_repo = Some((owner.to_string(), name.to_string()));
                        p.default_branch = repo.default_branch.clone();
                        p.repo_url = repo.url.clone();
                        p.viewer_permission = repo.viewer_permission.clone();
                        p.login = login.clone().unwrap_or_default();
                    } else {
                        p.default_repo = None;
                    }
                    p.remotes = remotes;
                    p.availability = Some(availability);
                    if !matches!(p.availability, Some(ide_github::GhAvailability::Ready { .. })) {
                        not_ready = true;
                    } else {
                        // Auto-connect (behaviors row 3): one remote connects at once; several
                        // use the still-valid connection else the saved choice else the selector.
                        let saved = p.persist.repository.clone();
                        let current = if p.connection { Some(format!("{}/{}", p.owner, p.name)) } else { None };
                        let target: Option<String> =
                            if p.remotes.len() == 1 { Some(p.remotes[0].name_with_owner()) } else { current.or(saved) };
                        match target.filter(|t| p.remotes.iter().any(|r| &r.name_with_owner() == t)) {
                            Some(t) => {
                                let (o, n) = t.split_once('/').unwrap_or((t.as_str(), ""));
                                connect_target = Some((o.to_string(), n.to_string(), p.remotes.len() > 1));
                            }
                            None => p.connection = false,
                        }
                    }
                }
            }
        }
        if not_ready {
            // :194-196 — not ready drops the connection (the saved choice stays).
            disconnect(s, false);
        } else if let Some((o, n, remember)) = connect_target {
            connect_to(s, &o, &n, remember);
        }
    }

    // --- the list ---
    let list_result = s.github_panel.list_inbox.lock().ok().and_then(|mut g| g.take());
    if let Some((_seq, result)) = list_result {
        dirty = true;
        let p = &mut s.github_panel;
        p.loading = false;
        match result {
            Ok((page, items)) => {
                // reloadList keeps the rows until the first page arrives (data/list.ts:86-89).
                if page == 0 || items.len() > p.items.len() {
                    p.items = items.clone();
                }
                p.has_more = items.len() as u32 >= (page + 1) * PR_PAGE_SIZE;
                p.error = None;
                p.loaded = true;
            }
            Err(e) => {
                // "Can't load pull requests" + the raw message (ListPanel.tsx:68-83).
                p.error = Some(e);
            }
        }
        p.rev += 1;
    }

    // --- the details ---
    let view_result = s.github_panel.view_inbox.lock().ok().and_then(|mut g| g.take());
    if let Some((_seq, result)) = view_result {
        dirty = true;
        let p = &mut s.github_panel;
        match result {
            Ok((_n, d)) => {
                p.details = Some(Details {
                    number: d.summary.number,
                    title: d.summary.title,
                    state: d.summary.state,
                    is_draft: d.summary.is_draft,
                    author: d.summary.author,
                    body: d.body,
                    base_ref: d.summary.base_ref,
                    head_ref: d.summary.head_ref,
                    url: d.summary.url,
                    labels: d.summary.labels.into_iter().map(|l| (l.name, l.color)).collect(),
                    review_decision: d.summary.review_decision,
                    created_at: d.summary.created_at,
                    updated_at: d.summary.updated_at,
                    files: d.files.into_iter().map(|f| (f.path, f.change_type, f.additions, f.deletions)).collect(),
                    commits: d.commits.len(),
                    mergeable: d.mergeable,
                    assignees: d.assignees,
                    reviewers: d.reviewers.into_iter().map(|r| (r.login, r.state)).collect(),
                    checks: d
                        .checks
                        .into_iter()
                        .map(|c| {
                            let name = match c.status {
                                ide_github::CheckStatus::Success => "success",
                                ide_github::CheckStatus::Failure => "failed",
                                ide_github::CheckStatus::Pending => "pending",
                                ide_github::CheckStatus::Cancelled => "cancelled",
                                ide_github::CheckStatus::Skipped => "skipped",
                                ide_github::CheckStatus::Neutral => "neutral",
                            };
                            (c.name, name, c.url)
                        })
                        .collect(),
                });
                p.details_error = None;
            }
            Err(e) => {
                // DetailsPanel.tsx:59-68: the raw message + Retry.
                p.details = None;
                p.details_error = Some(e);
            }
        }
        p.rev += 1;
    }

    // --- the streaming ops (checkout / push / create), data/local.ts:30-62 ---
    let stream_result = s.github_panel.stream_inbox.lock().ok().and_then(|mut g| g.take());
    if let Some((_seq, result)) = stream_result {
        dirty = true;
        let kind = s.github_panel.busy.as_ref().map(|b| b.kind.clone());
        // The reference swallows the failure balloon when the user cancelled
        // (`if (!isCancelled(e))`, data/local.ts:50) - the token is the authority here.
        let cancelled = s.github_panel.busy.as_ref().is_some_and(|b| b.cancel.is_cancelled());
        s.github_panel.busy = None;
        if let Ok(mut g) = s.github_panel.progress_lines.lock() {
            g.clear();
        }
        let (url, error) = match result {
            Ok(u) => (u, None),
            Err(e) => (String::new(), Some(e)),
        };
        match kind {
            Some(StreamKind::Checkout(n)) => match &error {
                // withBusy's failure balloon (data/local.ts:49-57): `Couldn't check out #N`,
                // body = gh's message verbatim. A CANCELLED job notifies NOTHING (:50).
                Some(e) if !cancelled => crate::app::notify_vcs_error(s, &format!("Couldn't check out #{n}"), e),
                Some(_) => {}
                None => {
                    // :78-84 the success info balloon ("Checked out pull request #N").
                    crate::app::notify(s, &format!("Checked out pull request #{n}"));
                    // VcsChanged (src-tauri github.rs:112): branch widget + refs refresh; the
                    // list reloads like the reference's post-checkout refetch.
                    crate::app::refresh(s);
                    reload_list(s);
                }
            },
            Some(StreamKind::Push { branch, remote, target }) => {
                let pushed_line = format!("{branch} \u{2192} {remote}/{target}");
                let go_create = {
                    let p = &mut s.github_panel;
                    if let Some(e) = error.clone().filter(|_| !cancelled) {
                        // store.ts:396-399 `Push failed: {error}`.
                        if let Some(c) = p.create.as_mut() {
                            c.creation = Some(Creation::Error(format!("Push failed: {e}")));
                            c.push_dialog = None;
                        }
                        false
                    } else {
                        if let Some(c) = p.create.as_mut() {
                            c.creation = Some(Creation::Creating);
                        }
                        p.rev += 1;
                        true
                    }
                };
                if go_create {
                    stash::log_console(&s.console_log, ConsoleKind::Info, &pushed_line);
                    if let Some(pr) = build_create(s) {
                        let base = pr.base.clone();
                        start_stream(s, "Creating a pull request", StreamKind::Create { base }, Some(pr));
                    }
                }
            }
            Some(StreamKind::Create { .. }) => {
                if let Some(e) = error.filter(|_| !cancelled) {
                    let p = &mut s.github_panel;
                    if let Some(c) = p.create.as_mut() {
                        c.creation = Some(Creation::Error(e));
                    }
                    p.rev += 1;
                } else {
                    // store.ts:434-437: created → open the #N tab and close the create tab.
                    let n = url.rsplit('/').next().and_then(|t| t.parse::<u32>().ok());
                    {
                        let p = &mut s.github_panel;
                        if let Some(c) = p.create.as_mut() {
                            c.creation = Some(Creation::Created);
                        }
                        p.create = None;
                        p.rev += 1;
                    }
                    reload_list(s);
                    if let Some(n) = n {
                        open_pull_request(s, n);
                    } else {
                        s.github_panel.tab = Tab::List;
                    }
                    crate::app::notify(s, &format!("Pull request created: {url}"));
                }
            }
            None => {}
        }
    }

    // --- the banner's live last line (useGhBusy out.onmessage, data/local.ts:45) ---
    {
        let last = s.github_panel.progress_lines.lock().ok().and_then(|g| g.last().cloned()).unwrap_or_default();
        if let Some(b) = s.github_panel.busy.as_mut() {
            if last != b.line {
                b.line = last;
                dirty = true;
            }
        }
    }
    dirty
}

fn build_create(s: &mut App) -> Option<ide_github::CreatePullRequest> {
    let c = s.github_panel.create.as_ref()?;
    // Both sides must be chosen; `gh pr create` takes the head from the checked-out branch,
    // so the flag only validates the direction (create/store.ts:411).
    c.head.clone()?;
    Some(ide_github::CreatePullRequest {
        title: c.title.text.trim().to_string(),
        body: c.description.text.clone(),
        base: c.base.clone()?,
        // The draft arm of the option button (CreatePanel.tsx:236).
        draft: c.draft,
        // The shell pushed the head already when it had to; ide-github's own `push` flag stays
        // false so the two push paths never overlap (create/store.ts:381-404 does the push).
        push: false,
    })
}

// ---------------------------------------------------------------------------
// Actions (index.ts:58-249 + runtime.ts)

pub fn is_github_action(id: &str) -> bool {
    matches!(
        id,
        "github.pullRequests"
            | "github.createPullRequest"
            | "github.checkoutPullRequest"
            | "github.openInBrowser"
            | "github.refresh"
            | "github.changeRepository"
            | "github.pullRequest.show"
            | "github.pullRequest.checkoutBranch"
            | "github.pullRequest.openInBrowser"
            | "github.pullRequest.copyUrl"
            | "github.pullRequest.refresh"
    )
}

pub fn github_dispatch(s: &mut App, id: &str, tx: &mut dyn UiOps) -> bool {
    if !s.engine.is_git() {
        return false;
    }
    let _ = tx;
    match id {
        // `github.pullRequests` (runtime.ts:35-41): show the tool window.
        "github.pullRequests" => {
            s.tw.show("pullRequests");
            crate::app::save_tw_layout(s);
            let first = s.github_panel.availability.is_none();
            if first {
                refresh_connection(s);
            } else if s.github_panel.connection && s.github_panel.loaded {
                // Auto-refresh on show (PullRequestsToolWindow.tsx:172-175).
                reload_list(s);
            }
            s.github_panel.rev += 1;
            true
        }
        // `github.createPullRequest` (`runtime.ts:43-46` → `openCreatePullRequest`,
        // toolwindow/open.ts:33-35): SHOW the window, connect when not connected yet, and
        // open the tab only once a connection exists.
        "github.createPullRequest" => {
            s.tw.show("pullRequests");
            crate::app::save_tw_layout(s);
            if s.github_panel.connection {
                open_create(s);
            } else {
                s.github_panel.pending_create = true;
                refresh_connection(s);
            }
            s.github_panel.rev += 1;
            true
        }
        // `github.checkoutPullRequest` (runtime.ts:47-51): show the window first (connecting
        // when needed); then the selected/context PR, else the number dialog.
        "github.checkoutPullRequest" => {
            s.tw.show("pullRequests");
            crate::app::save_tw_layout(s);
            if s.github_panel.connection {
                let context = s.github_panel.tab.clone_details().or(s.github_panel.list_selection);
                match context {
                    Some(n) => {
                        checkout_pr(s, n);
                    }
                    None => {
                        let p = &mut s.github_panel;
                        p.checkout_dialog = Some(TextEdit::default());
                        p.rev += 1;
                    }
                }
            } else {
                s.github_panel.pending_checkout = true;
                refresh_connection(s);
            }
            true
        }
        // `github.refresh` (runtime.ts:58-61): refreshConnection + reloadList.
        "github.refresh" => {
            refresh_connection(s);
            true
        }
        // `github.changeRepository` (:293-295): disconnect({forget:true}) → the selector.
        "github.changeRepository" => {
            disconnect(s, true);
            true
        }
        "github.pullRequest.show" => {
            if let Some(n) = s.github_panel.list_selection {
                open_pull_request(s, n);
            }
            true
        }
        "github.pullRequest.checkoutBranch" => {
            if let Some(n) = s.github_panel.list_selection {
                checkout_pr(s, n);
            }
            true
        }
        "github.pullRequest.openInBrowser" | "github.openInBrowser" => {
            // runtime.ts:48/53: show the window first; connecting when needed; then open.
            s.tw.show("pullRequests");
            crate::app::save_tw_layout(s);
            if !s.github_panel.connection {
                s.github_panel.pending_open = true;
                refresh_connection(s);
                return true;
            }
            let url = match id {
                "github.openInBrowser" => s.github_panel.repo_url.clone(),
                _ => s
                    .github_panel
                    .items
                    .iter()
                    .find(|p| Some(p.number) == s.github_panel.list_selection)
                    .map(|p| p.url.clone())
                    .or_else(|| s.github_panel.details.as_ref().map(|d| d.url.clone()))
                    .unwrap_or_default(),
            };
            if !url.is_empty() {
                open_url(s, tx, &url);
            }
            true
        }
        "github.pullRequest.copyUrl" => {
            let url = s
                .github_panel
                .details
                .as_ref()
                .map(|d| d.url.clone())
                .or_else(|| {
                    s.github_panel
                        .items
                        .iter()
                        .find(|p| Some(p.number) == s.github_panel.list_selection)
                        .map(|p| p.url.clone())
                })
                .unwrap_or_default();
            if !url.is_empty() {
                tx.copy_text(&url);
                crate::app::show_status_info(s, "Pull request URL copied");
            }
            true
        }
        "github.pullRequest.refresh" => {
            if let Some(n) = s.github_panel.tab.clone_details() {
                view_pull_request(s, n);
            }
            true
        }
        _ => false,
    }
}

impl Tab {
    fn clone_details(self) -> Option<u32> {
        match self {
            Tab::Details(n) => Some(n),
            _ => None,
        }
    }
}

/// `openInBrowser` (`data/local.ts:175-177` → `platform/openUrl.ts` → the tauri opener plugin):
/// the real system open through rune's `Tx::open_url`. When `--evidence-url <file>` is set the
/// URL is also appended to that file so the flow is provable headless (harness hook).
pub fn open_url(s: &mut App, tx: &mut dyn UiOps, url: &str) {
    if let Some(file) = s.evidence_url_file.clone() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
            use std::io::Write;
            let _ = writeln!(f, "{url}");
        }
    }
    tx.open_url(url);
}

/// `openCreateTab()` (`toolwindow/open.ts:32-38` + `create/store.ts:146-173` initCreate).
pub fn open_create(s: &mut App) {
    let p = &mut s.github_panel;
    p.tab = Tab::Create;
    p.pending_create = false;
    if p.create.is_none() {
        p.create = Some(CreateForm::blank());
    }
    p.rev += 1;
    init_create(s);
}

/// `initCreate` (`create/store.ts:146-173`): the branch list + the default direction, then the
/// commits of `base..head`. Everything the engine is asked for is collected first and written
/// back afterwards, so no panel borrow ever crosses an engine call.
pub fn init_create(s: &mut App) {
    let (remotes, remote_names, default_branch, current, base_remote) = {
        let p = &s.github_panel;
        let branches: Vec<(String, bool, Option<String>, Option<String>)> = s
            .engine
            .vcs_branches()
            .unwrap_or_default()
            .iter()
            .map(|b| (b.name.clone(), b.remote, b.upstream.clone(), (!b.commit.is_empty()).then(|| b.commit.clone())))
            .collect();
        (
            branches,
            p.remotes.iter().map(|r| r.remote.clone()).collect::<Vec<_>>(),
            p.default_branch.clone(),
            s.engine.branch_label(),
            p.remotes.first().map(|r| r.remote.clone()).unwrap_or_else(|| "origin".to_string()),
        )
    };
    let dir = default_direction(&remotes, &remote_names, &base_remote, &default_branch, Some(&current));
    // Base options: the base repo's remote branches without HEAD, sorted (:52-60).
    let base_options: Vec<String> =
        remote_branches_of(&remotes, &dir.base_remote).into_iter().filter(|n| n != "HEAD").collect();
    // Head options: the Local section then the Remote one (:130-194).
    let mut head_options: Vec<(String, bool)> =
        remotes.iter().filter(|(_, r, _, _)| !*r).map(|(n, _, _, _)| (n.clone(), false)).collect();
    head_options.sort_by(|a, b| a.0.cmp(&b.0));
    let mut rem: Vec<(String, bool)> =
        remote_branches_of(&remotes, &dir.base_remote).into_iter().filter(|n| n != "HEAD").map(|n| (n, true)).collect();
    rem.sort();
    head_options.append(&mut rem);

    let (base, head) = (dir.base_branch.clone(), dir.head_branch.clone());
    let mut commits: Vec<(String, String)> = Vec::new();
    let mut check: Option<Check> = None;
    if let (Some(b), Some(h)) = (&base, &head) {
        // generateTitle (create/model.ts:147-149): the only commit's subject, else the branch.
        let range = format!("origin/{b}..{h}");
        match s.engine.vcs_log(&log_query_for(&range)) {
            Ok(list) => {
                commits = list.iter().map(|cm| (cm.id.chars().take(7).collect(), cm.summary.clone())).collect();
                check = Some(check_branches(&commits, b, h, dir.tracked_base.as_deref()));
            }
            Err(e) => check = Some(Check::Error(e)),
        }
    }
    {
        let p = &mut s.github_panel;
        let Some(c) = p.create.as_mut() else { return };
        c.base_options = base_options;
        c.head_options = head_options;
        c.base = base.clone();
        c.head = head.clone();
        c.commits = commits.clone();
        if let Some(h) = &head {
            c.apply_auto_title(h);
        }
        c.check = check;
        c.needs_push_state(&remotes, &remote_names);
        c.ready = true;
        c.init_error = None;
        p.rev += 1;
    }
}

/// A `git log base..head` query (ide-vcs LogQuery: `range` is the revision-range field,
/// lib.rs:202-205, and takes precedence over `branch`; the reference caps at 10000,
/// create/store.ts:253-263).
pub fn log_query_for(range: &str) -> ide_vcs::LogQuery {
    let mut q = ide_vcs::LogQuery::default();
    q.range = Some(range.to_string());
    q.limit = 10_000;
    q
}

/// `generateTitle` (`create/model.ts:147-149`).
pub fn generate_title(commits: &[(String, String)], head: &str) -> String {
    if commits.len() == 1 { commits[0].1.clone() } else { head.to_string() }
}

/// The `defaultBranch: {...} | null` shape `checkBranches` needs (`create/model.ts:107-124`).
pub struct Direction {
    pub base_remote: String,
    pub base_branch: Option<String>,
    pub head_branch: Option<String>,
    /// The head's tracked upstream branch name (same-repo only), for the noChanges check.
    pub tracked_base: Option<String>,
}

/// `defaultDirection` (`create/model.ts:107-124`) + `defaultBaseBranch` (:74-82): base = the
/// default branch (else master, else main) of the connected repository's remote; head = the
/// current local branch.
pub fn default_direction(
    branches: &[(String, bool, Option<String>, Option<String>)],
    remote_names: &[String],
    base_remote: &str,
    default_branch: &Option<String>,
    current: Option<&str>,
) -> Direction {
    let names: Vec<String> = branches
        .iter()
        .filter(|(n, r, _, _)| *r && n.starts_with(&format!("{base_remote}/")))
        .map(|(n, _, _, _)| n[base_remote.len() + 1..].to_string())
        .collect();
    let mut cands: Vec<String> = Vec::new();
    if let Some(db) = default_branch {
        cands.push(db.clone());
    }
    cands.push("master".to_string());
    cands.push("main".to_string());
    let base_branch = cands.into_iter().find(|c| names.contains(c));
    let upstream = current
        .and_then(|cur| branches.iter().find(|(n, r, _, _)| !r && n == cur).and_then(|(_, _, up, _)| up.clone()));
    let tracked_base = upstream
        .as_deref()
        .and_then(|up| split_remote_branch(up, remote_names))
        .filter(|(r, _)| r == base_remote)
        .map(|(_, b)| b);
    Direction {
        base_remote: base_remote.to_string(),
        base_branch,
        head_branch: current.map(str::to_string),
        tracked_base,
    }
}

/// `splitRemoteBranch` (`create/model.ts:41-48`): "origin/main" → ("origin","main") when the
/// remote name is known.
pub fn split_remote_branch(name: &str, remotes: &[String]) -> Option<(String, String)> {
    let remote = remotes.iter().find(|r| name.starts_with(&format!("{r}/")))?;
    Some((remote.clone(), name[remote.len() + 1..].to_string()))
}

/// `remoteBranchesOf` (`create/model.ts:52-60`): a remote's branches, sorted by name.
pub fn remote_branches_of(branches: &[(String, bool, Option<String>, Option<String>)], remote: &str) -> Vec<String> {
    let pre = format!("{remote}/");
    let mut v: Vec<String> = branches
        .iter()
        .filter(|(n, r, _, _)| *r && n.starts_with(&pre))
        .map(|(n, _, _, _)| n[pre.len()..].to_string())
        .collect();
    v.sort();
    v
}

/// `checkBranches` (`create/model.ts:198-211`): head tracks base → noChanges; no commits over the
/// base → noChanges; else ok (the alreadyExists arm is the REST PR search the shell cannot ask
/// `gh pr list` cheaply for — registered D-30).
pub fn check_branches(commits: &[(String, String)], base: &str, head: &str, tracked_base: Option<&str>) -> Check {
    if tracked_base == Some(base) {
        return Check::NoChanges { base: base.to_string(), head: head.to_string() };
    }
    if commits.is_empty() {
        return Check::NoChanges { base: base.to_string(), head: head.to_string() };
    }
    Check::Ok
}

/// `canCreate` (`create/store.ts:368-370`).
pub fn can_create(c: &CreateForm) -> bool {
    c.check.as_ref().is_some_and(|x| *x == Check::Ok) && matches!(&c.creation, None | Some(Creation::Error(_)))
}

impl CreateForm {
    /// `needsPush`/`pushTarget` (`create/model.ts:160-175`): the head stays put when it is a
    /// remote branch (`createFromForm` only pushes `kind === "local"`, store.ts:416) or its
    /// upstream already is `remote/name` at the same tip.
    pub fn needs_push_state(
        &mut self,
        branches: &[(String, bool, Option<String>, Option<String>)],
        remotes: &[String],
    ) {
        let Some(head) = self.head.clone() else {
            self.needs_push = false;
            return;
        };
        let local = branches.iter().find(|(n, r, _, _)| !r && *n == head);
        if local.is_none() {
            self.needs_push = false;
            return;
        };
        let Some(up) = local.and_then(|(_, _, up, _)| up.clone()) else {
            self.needs_push = true;
            return;
        };
        let Some((remote, name)) = split_remote_branch(&up, remotes) else {
            self.needs_push = true;
            return;
        };
        let local_tip = local.and_then(|(_, _, _, c)| c.clone());
        let remote_tip = branches
            .iter()
            .find(|(n, r, _, _)| *r && *n == format!("{remote}/{name}"))
            .and_then(|(_, _, _, c)| c.clone());
        self.needs_push = match (local_tip, remote_tip) {
            (Some(l), Some(rt)) => l != rt,
            _ => true,
        };
    }
}

// ---------------------------------------------------------------------------
// The view: the Pull Requests tool window

/// The whole tool window (`toolwindow/PullRequestsToolWindow.tsx`): the header (title + content
/// tabs + header actions) over the gated body. Mounted by `app::tool_window` for "pullRequests".
pub fn pr_window(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let header = row()
        .key("tw-pullRequests-header")
        .label("Pull Requests")
        .w_full()
        .h(40.0)
        .shrink()
        .gap(6.0)
        .pl(8.0)
        .pr(6.0)
        .items_center()
        .child(
            text("Pull Requests")
                .key("tw-pullRequests-title")
                .font(k.ty.ui_medium)
                .color(t.fg_emphasis)
                .label("Pull Requests"),
        )
        .children(header_tabs(s, k))
        .child(row().key("tw-pullRequests-spacer").grow(1.0).w_full())
        .children(header_actions(s, k));
    col()
        .key("toolwindow-pullRequests")
        .role("region")
        .label("Pull Requests")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .radius(8.0)
        .fill(t.bg_island)
        .child(header)
        .child(body(s, k, layer))
}

/// `PullRequestsTabs` (:236-268): rendered only while connected (`:241` returns null otherwise).
fn header_tabs(s: &App, k: &Kit) -> Option<El> {
    let p = &s.github_panel;
    let t = theme::tokens();
    let mut bar = row().key("pr-tabs").role("tablist").label("Pull request tabs").gap(2.0).items_center().shrink();
    if !p.connection {
        // `PullRequestsTabs` returns null while not connected (:241): no tablist node.
        return None;
    }
    let repo = p.display_name();
    let mut items: Vec<(String, String, bool)> = vec![("list".to_string(), repo.clone(), false)];
    for n in &p.open_prs {
        items.push((format!("pr:{n}"), format!("#{n}"), true));
    }
    if p.tab == Tab::Create {
        items.push(("create".to_string(), format!("New Pull Request at {repo}"), true));
    }
    for (id, label, closable) in items {
        let active = p.tab.id() == id;
        let key = format!("pr-tab-{id}");
        let mut tab = row()
            .key(key.clone())
            .role("tab")
            .label(label.clone())
            .a11y_selected(active)
            .h(22.0)
            .shrink()
            .radius(4.0)
            .pl(6.0)
            .pr(if closable { 2.0 } else { 6.0 })
            .gap(4.0)
            .items_center()
            .child(
                text(label.clone())
                    .font(k.ty.small)
                    .color(if active { t.fg_strong } else { t.fg_muted })
                    .label(label.clone()),
            )
            .hover(t.bg_toolbar_hover)
            .on_press({
                let tab_id = id.clone();
                move |a: &mut App, _tx: &mut rune::Tx| select_tab(a, &tab_id)
            });
        if closable {
            let close_id = id.clone();
            tab = tab.child(
                row()
                    .key(format!("{key}-close"))
                    .role("button")
                    .label("Close Tab".to_string())
                    .help("Close Tab".to_string())
                    .w(16.0)
                    .h(16.0)
                    .shrink()
                    .center()
                    .child(icon(&icons::CLOSE, 12.0).color(t.fg_muted))
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| close_tab(a, &close_id)),
            );
        }
        bar = bar.child(tab);
    }
    Some(bar)
}

/// `selectTab(id)` (store.ts:27); the create tab (re)initialises the form.
fn select_tab(s: &mut App, id: &str) {
    {
        let p = &mut s.github_panel;
        p.chip_menu = None;
        p.quick_menu = false;
        p.history_menu = false;
    }
    match id {
        "list" => {
            let p = &mut s.github_panel;
            p.tab = Tab::List;
            // Auto-refresh on show (PullRequestsToolWindow.tsx:172-175), only when already loaded.
            if p.loaded {
                reload_list(s);
            }
        }
        "create" => open_create(s),
        _ => {
            let n = id.strip_prefix("pr:").and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
            let stale = s.github_panel.details.as_ref().is_none_or(|d| d.number != n);
            s.github_panel.tab = Tab::Details(n);
            s.github_panel.rev += 1;
            if stale {
                view_pull_request(s, n);
            }
        }
    }
    s.github_panel.rev += 1;
}

/// `PullRequestsHeaderActions` (:271-280): plus + locate, hidden entirely while not connected;
/// plus the ⋮ menu's own row (headerMenu :283-290 — connected AND remotes.length > 1).
fn header_actions(s: &App, k: &Kit) -> Option<El> {
    if !s.github_panel.connection {
        return None;
    }
    let t = theme::tokens();
    let btn = |key: &str, label: &'static str, glyph: &'static rune::Icon, run: fn(&mut App, &mut rune::Tx)| {
        row()
            .key(key)
            .role("button")
            .label(label.to_string())
            .help(label.to_string())
            .w(20.0)
            .h(20.0)
            .shrink()
            .radius(4.0)
            .center()
            .child(icon(glyph, 16.0).color(t.fg_muted))
            .hover(t.bg_toolbar_hover)
            .on_press(run)
    };
    let change_repo = (s.github_panel.remotes.len() > 1).then(|| {
        text("Change Repository or Account…")
            .key("pr-change-repository")
            .role("button")
            .font(k.ty.small)
            .color(t.fg_muted)
            .label("Change Repository or Account…")
            .hover(t.bg_toolbar_hover)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| disconnect(a, true))
    });
    Some(
        row()
            .key("tw-pullRequests-header-actions")
            .gap(4.0)
            .items_center()
            .shrink()
            .children(change_repo)
            .child(btn("pr-create", "Create Pull Request…", &icons::PLUS, |a, _tx| open_create(a)))
            .child(btn("pr-locate", "Select Opened Pull Request", &icons::LOCATE, |a, _tx| {
                // `github.selectOpenedPullRequest` (runtime.ts:63-71): the pull request of the
                // current branch, else the list selection.
                let n = a
                    .github_panel
                    .items
                    .iter()
                    .find(|p| p.head_ref == a.engine.branch_label())
                    .map(|p| p.number)
                    .or(a.github_panel.list_selection);
                if let Some(n) = n {
                    open_pull_request(a, n);
                }
            })),
    )
}

/// The window body's gate (`PullRequestsToolWindow.tsx:203-220`), as data so the state machine is
/// testable without a renderer.
#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    /// No availability yet (the spinner shows while `checking`).
    Connecting,
    Unavailable(ide_github::GhAvailability),
    Tabs,
    Selector,
}

pub fn gate(availability: Option<&ide_github::GhAvailability>, connected: bool, connecting: bool) -> Gate {
    let Some(a) = availability else { return Gate::Connecting };
    if !matches!(a, ide_github::GhAvailability::Ready { .. }) {
        return Gate::Unavailable(a.clone());
    }
    if connected {
        return Gate::Tabs;
    }
    if connecting {
        return Gate::Connecting;
    }
    Gate::Selector
}

/// The gated body (:198-221), in the reference's exact order.
fn body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let p = &s.github_panel;
    match gate(p.availability.as_ref(), p.connection, p.connecting) {
        Gate::Connecting => loading_line(s, k, p.checking),
        Gate::Unavailable(a) => unavailable(s, k, &a),
        Gate::Tabs => {
            let mut out = col().key("pr-connected").role("region").label("Pull requests").grow(1.0).min_h(0.0).w_full();
            if let Some(banner) = busy_banner(s, k) {
                out = out.child(banner);
            }
            out.child(match p.tab {
                Tab::List => list_tab(s, k, layer),
                Tab::Details(n) => details_tab(s, k, n),
                Tab::Create => create_tab(s, k),
            })
        }
        Gate::Selector => selector(s, k),
    }
}

fn loading_line(_s: &App, k: &Kit, spinner: bool) -> El {
    let t = theme::tokens();
    row()
        .key("pr-connecting")
        .role("status")
        .label("Connecting to GitHub\u{2026}")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .items_center()
        .justify_center()
        .gap(6.0)
        .child(row().key("pr-connecting-spinner").w(if spinner { 14.0 } else { 0.0 }).h(14.0).shrink())
        .child(
            text("Connecting to GitHub\u{2026}")
                .key("pr-connecting-text")
                .font(k.ty.ui)
                .color(t.fg_secondary)
                .label("Connecting to GitHub\u{2026}"),
        )
}

/// The four Unavailable panels as pure data: `(title, body lines, action labels in button order)`.
/// The view renders exactly this, the tests pin it (`PullRequestsToolWindow.tsx:30-98`; the body
/// is the reference's `<T>` fragments joined by single spaces, with the `<code>` spans kept as
/// plain words — the kit has no inline-code node).
pub fn unavailable_copy(availability: &ide_github::GhAvailability) -> (&'static str, Vec<String>, Vec<&'static str>) {
    match availability {
        ide_github::GhAvailability::NotInstalled => (
            "GitHub CLI is not installed",
            vec!["Pull requests use the gh command line tool. Install it, then run gh auth login.".to_string()],
            vec!["Install gh\u{2026}", "Retry"],
        ),
        ide_github::GhAvailability::NotLoggedIn { .. } => (
            "Not logged in to GitHub",
            vec!["Run gh auth login in a terminal, then retry.".to_string()],
            vec!["Run gh auth login", "Retry"],
        ),
        ide_github::GhAvailability::NotGitHub { message } => (
            "No GitHub repository",
            vec!["This project has no remote on GitHub.".to_string(), message.clone()],
            vec!["Retry"],
        ),
        ide_github::GhAvailability::Error { message } => {
            ("Could not reach GitHub", vec![message.clone()], vec!["Retry"])
        }
        ide_github::GhAvailability::Ready { .. } => ("", Vec::new(), Vec::new()),
    }
}

/// `Unavailable` (:30-98) — the four verbatim states.
fn unavailable(_s: &App, k: &Kit, availability: &ide_github::GhAvailability) -> El {
    let t = theme::tokens();
    let mut card = col()
        .key("pr-unavailable")
        .role("region")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .items_center()
        .justify_center()
        .gap(6.0)
        .padding(12.0);
    let (title, body_lines, _actions) = unavailable_copy(availability);
    card = card.child(
        text(title.to_string())
            .key("pr-unavailable-title")
            .font(k.ty.ui_medium)
            .color(t.fg_strong)
            .label(title.to_string()),
    );
    for (i, line) in body_lines.iter().enumerate() {
        card = card.child(
            text(line.clone())
                .key(if i == 0 { "pr-unavailable-body".to_string() } else { "pr-unavailable-hint".to_string() })
                .font(k.ty.small)
                .color(if i == 0 { t.fg_secondary } else { t.fg_secondary })
                .label(line.clone()),
        );
    }
    // The action row: the state-specific button(s) then Retry, from the copy tuple — one source
    // for every label (:41-46, :59-74, :82, :93).
    let mut actions = row().key("pr-unavailable-actions").gap(8.0).mt(4.0).items_center();
    for label in _actions {
        if label == "Retry" {
            actions = actions.child(
                Button::new("Retry")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| refresh_connection(a))
                    .build(k)
                    .key("pr-retry"),
            );
            continue;
        }
        if label == "Install gh\u{2026}" {
            actions = actions.child(
                Button::new(label)
                    .variant(ButtonVariant::Ghost)
                    // openInBrowser("https://cli.github.com") (:43).
                    .on_press(|_a: &mut App, tx: &mut rune::Tx| {
                        let _ = tx.open_url("https://cli.github.com");
                    })
                    .build(k)
                    .key("pr-install-gh"),
            );
            continue;
        }
        // "Run gh auth login" (:60-72, primary).
        actions = actions.child(
            Button::new(label)
                .variant(ButtonVariant::Submit)
                .on_press(run_auth_login)
                .build(k)
                .key("pr-run-auth-login"),
        );
    }
    card.child(actions)
}

/// D-26: the reference runs `gh auth login` in a terminal (`terminal.runCommand`); this shell has
/// no terminal provider, so it opens the manual page and names the command verbatim.
fn run_auth_login(a: &mut App, tx: &mut rune::Tx) {
    let _ = tx.open_url("https://cli.github.com/manual/gh_auth_login");
    crate::app::notify(a, "Run gh auth login in a terminal, then retry.");
}

/// `RepositorySelector` (:100-133): the "Repository" select + "View Pull Requests" + the error line.
fn selector(s: &App, k: &Kit) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    let pre = p
        .default_repo
        .as_ref()
        .map(|(o, n)| format!("{o}/{n}"))
        .or_else(|| p.remotes.first().map(|r| r.name_with_owner()))
        .unwrap_or_default();
    let mut el = col()
        .key("pr-selector")
        .role("region")
        .label("Repository")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(12.0)
        .gap(8.0);
    el = el.child(
        row()
            .key("pr-selector-row")
            .gap(8.0)
            .items_center()
            .child(
                row()
                    .key("pr-selector-value")
                    .role("combobox")
                    .label("Repository".to_string())
                    .help("Repository".to_string())
                    .h(24.0)
                    .shrink()
                    .px(6.0)
                    .radius(4.0)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_button)
                    .items_center()
                    .gap(4.0)
                    .child(text(pre.clone()).font(k.ty.ui).color(t.fg_strong).label(pre.clone()))
                    .child(icon(&icons::CHEVRON_DOWN, 12.0).color(t.fg_icon))
                    .hover(t.bg_toolbar_hover)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.github_panel;
                        p.filter_menu = !p.filter_menu;
                        p.rev += 1;
                    }),
            )
            .child(
                Button::new("View Pull Requests")
                    .variant(ButtonVariant::Submit)
                    .disabled(pre.is_empty() || p.connecting)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let target = a
                            .github_panel
                            .default_repo
                            .clone()
                            .or_else(|| a.github_panel.remotes.first().map(|r| (r.owner.clone(), r.name.clone())));
                        if let Some((o, n)) = target {
                            let p = &mut a.github_panel;
                            p.connecting = true;
                            p.rev += 1;
                            let remember = a.github_panel.remotes.len() > 1;
                            connect_to(a, &o, &n, remember);
                        }
                    })
                    .build(k)
                    .key("pr-selector-view"),
            )
            .children(p.connecting.then(|| row().key("pr-selector-spinner").w(14.0).h(14.0).shrink())),
    );
    if p.filter_menu {
        // The options list renders IN-CARD (D-21: kit overlays report rect 0 to headless input).
        let mut opts = col().key("pr-selector-options").role("listbox").label("Repository").gap(1.0).mt(2.0);
        for r in &p.remotes {
            let nwo = r.name_with_owner();
            let label = repository_display_name(&p.remotes, r, true);
            opts = opts.child(
                row()
                    .key(format!("pr-selector-opt-{}", nwo.replace('/', "-")))
                    .role("option")
                    .label(label.clone())
                    .a11y_selected(nwo == pre)
                    .h(22.0)
                    .shrink()
                    .px(6.0)
                    .items_center()
                    .child(text(label.clone()).font(k.ty.ui).color(t.fg_strong).label(label))
                    .hover(t.bg_toolbar_hover)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        let (o, n) = nwo.split_once('/').unwrap_or((nwo.as_str(), ""));
                        let p = &mut a.github_panel;
                        p.default_repo = Some((o.to_string(), n.to_string()));
                        p.filter_menu = false;
                        p.rev += 1;
                    }),
            );
        }
        el = el.child(opts);
    }
    if let Some(e) = p.connection_error.as_deref() {
        // .error = var(--danger) (ToolWindow.module.css:72-75).
        el = el.child(
            text(e.to_string())
                .key("pr-selector-error")
                .role("alert")
                .font(k.ty.small)
                .color(t.danger)
                .label(e.to_string()),
        );
    }
    el
}

/// `BusyBanner` (:135-146): role="status", Spinner + title + the last output line + Cancel.
fn busy_banner(s: &App, k: &Kit) -> Option<El> {
    let b = s.github_panel.busy.as_ref()?;
    let t = theme::tokens();
    Some(
        row()
            .key("pr-banner")
            .role("status")
            .label(b.title.clone())
            .w_full()
            .min_h(26.0)
            .shrink()
            .pl(10.0)
            .pr(6.0)
            .gap(6.0)
            .items_center()
            .fill(t.bg_elev)
            .child(row().key("pr-banner-spinner").w(12.0).h(12.0).shrink())
            .child(
                text(b.title.clone()).key("pr-banner-title").font(k.ty.small).color(t.fg_strong).label(b.title.clone()),
            )
            .child(
                text(b.line.clone())
                    .key("pr-banner-line")
                    .font(k.ty.small)
                    .color(t.fg_muted)
                    .truncate()
                    .label(b.line.clone()),
            )
            .child(
                row()
                    .key("pr-banner-cancel")
                    .role("button")
                    .label("Cancel".to_string())
                    .help("Cancel".to_string())
                    .w(20.0)
                    .h(20.0)
                    .shrink()
                    .center()
                    .child(icon(&icons::CLOSE, 14.0).color(t.fg_muted))
                    .on_press(cancel_busy),
            ),
    )
}

// ---------------------------------------------------------------------------
// The list tab (ListPanel.tsx + SearchPanel.tsx)

/// The row height (`ListPanel.tsx:28`: 4 + 24 + 16 + 5).
pub const ROW_HEIGHT: f32 = 49.0;

fn list_tab(s: &App, k: &Kit, _layer: &mut Vec<El>) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    let mut out = col().key("pr-list").role("region").label("Pull requests").grow(1.0).min_h(0.0).w_full().pt(8.0);
    out = out.child(search_panel(s, k));
    if let Some(menu) = chip_menu(s, k) {
        out = out.child(menu);
    }
    if let Some(menu) = history_menu(s, k) {
        out = out.child(menu);
    }
    // The indeterminate stripe while a page loads (ListPanel.tsx:134, aria-label "Loading…").
    if p.loading {
        out = out.child(
            row()
                .key("pr-list-stripe")
                .role("progressbar")
                .label("Loading\u{2026}".to_string())
                .w_full()
                .h(3.0)
                .shrink()
                .fill(t.accent_soft),
        );
    }
    out.child(list_body(s, k))
}

/// `SearchPanel` (:334-388): the field, then the filter row (funnel + chips).
fn search_panel(s: &App, k: &Kit) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    let count = filter_count(&p.search);
    let mut el = col().key("pr-search").w_full().shrink().gap(2.0).pl(8.0).pr(8.0);
    el = el.child(
        TextInput::new(&p.typed)
            .label("Search pull requests")
            .placeholder("Search pull requests")
            .plain()
            .width(None)
            .on_edit(|a: &mut App| &mut a.github_panel.typed)
            // Enter applies the text (SearchPanel.tsx:71-75).
            .on_submit(|a: &mut App, _tx: &mut rune::Tx| {
                let text = a.github_panel.typed.text.clone();
                apply_search(a, &text);
            })
            .build(k)
            .key("pr-search-field"),
    );
    // The field's history button (SearchPanel.tsx:51-63: the leading icon opens the last 10
    // searches; here a trailing button since the kit field keeps its own icon slot — D-35).
    el = el.child(
        row()
            .key("pr-history-btn")
            .role("button")
            .label("Recent searches".to_string())
            .help("Recent searches".to_string())
            .a11y_selected(p.history_menu)
            .w(22.0)
            .h(22.0)
            .shrink()
            .radius(4.0)
            .center()
            .child(icon(&icons::HISTORY, 16.0).color(if p.history_menu { t.accent } else { t.fg_icon }))
            .hover(t.bg_toolbar_hover)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                let p = &mut a.github_panel;
                p.history_menu = !p.history_menu;
                p.quick_menu = false;
                p.chip_menu = None;
                p.rev += 1;
            }),
    );
    let mut row_el = row().key("pr-filter-row").w_full().shrink().gap(6.0).items_center();
    // The Quick Filters funnel (:100-106): pressed while open, badge dot when filters are set.
    row_el = row_el.child(
        row()
            .key("pr-quick-filters")
            .role("button")
            .label("Quick Filters".to_string())
            .help("Quick Filters".to_string())
            .a11y_selected(p.quick_menu)
            .w(22.0)
            .h(22.0)
            .shrink()
            .radius(4.0)
            .center()
            .child(icon(&icons::SHOW, 16.0).color(if p.quick_menu { t.accent } else { t.fg_icon }))
            .hover(t.bg_toolbar_hover)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                let p = &mut a.github_panel;
                p.quick_menu = !p.quick_menu;
                p.history_menu = false;
                p.chip_menu = None;
                p.rev += 1;
            }),
    );
    if count > 0 {
        // .badge = the 6px dot, --gh-unread #548af7 (List.module.css:29-39, palette.css:3).
        row_el =
            row_el.child(row().key("pr-quick-badge").w(6.0).h(6.0).shrink().radius(3.0).fill(rgba(0x54, 0x8a, 0xf7)));
    }
    // The chips row: role="toolbar", aria-label "Filters" (no catalog entry, stays English —
    // g15 gaps_uncertain row 2).
    let mut chips = row()
        .key("pr-chips")
        .role("toolbar")
        .label("Filters")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(4.0)
        .items_center()
        .scroll(ScrollSpec::default());
    for chip in Chip::ORDER {
        chips = chips.child(chip_el(s, k, chip));
    }
    el.child(row_el.child(chips)).children(quick_menu(s, k))
}

/// `FilterChip` (:113-169): unset = name + chevron; set = value + a `Reset {name}` ✕.
fn chip_el(s: &App, k: &Kit, chip: Chip) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    let value = chip_value(&p.search, chip);
    let set = value.is_some();
    let name = chip.title();
    let open = p.chip_menu == Some(chip);
    let label = value.clone().unwrap_or_else(|| name.to_string());
    let mut el = row()
        .key(format!("pr-chip-{}", chip.key()))
        .role("button")
        .label(label.clone())
        .help(name.to_string())
        .min_h(24.0)
        .shrink()
        .radius(4.0)
        .pl(6.0)
        .pr(if set { 2.0 } else { 4.0 })
        .gap(4.0)
        .items_center()
        .border_sides([1.0, 1.0, 1.0, 1.0], if open { t.accent } else { t.border_button })
        .child(
            text(label.clone())
                .font(k.ty.small)
                .color(if set { t.fg_strong } else { t.fg_icon })
                .truncate()
                .label(label),
        )
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            let p = &mut a.github_panel;
            p.chip_menu = if p.chip_menu == Some(chip) { None } else { Some(chip) };
            p.quick_menu = false;
            p.rev += 1;
        });
    if set {
        el = el.child(
            row()
                .key(format!("pr-chip-{}-reset", chip.key()))
                .role("button")
                .label(format!("Reset {name}"))
                .help(format!("Reset {name}"))
                .w(16.0)
                .h(16.0)
                .shrink()
                .center()
                .child(icon(&icons::CLOSE, 12.0).color(t.fg_icon))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| patch_search(a, |v| clear_field(v, chip))),
        );
    } else {
        el = el.child(icon(&icons::CHEVRON_DOWN, 12.0).color(t.fg_icon));
    }
    el
}

/// The chip's current value text (`FilterChip value=`, :346-384).
pub fn chip_value(v: &Search, chip: Chip) -> Option<String> {
    match chip {
        Chip::State => v.state.map(|s| state_text(s).to_string()),
        Chip::Author => v.author.clone(),
        Chip::Label => v.label.clone(),
        Chip::Assignee => v.assignee.clone(),
        Chip::Review => v.review_state.map(|r| review_text(r).to_string()),
        Chip::Sort => v.sort.map(|s| sort_text(s).to_string()),
    }
}

/// Clears one chip (the reference deletes the key, SearchPanel.tsx:335-339).
pub fn clear_field(v: &mut Search, chip: Chip) {
    match chip {
        Chip::State => v.state = None,
        Chip::Author => v.author = None,
        Chip::Label => v.label = None,
        Chip::Assignee => v.assignee = None,
        Chip::Review => v.review_state = None,
        Chip::Sort => v.sort = None,
    }
}

pub fn set_field(v: &mut Search, chip: Chip, text: &str) {
    match chip {
        Chip::State => {
            v.state = match text {
                "Open" => Some(SearchState::Open),
                "Closed" => Some(SearchState::Closed),
                "Merged" => Some(SearchState::Merged),
                _ => None,
            };
        }
        Chip::Review => {
            v.review_state = match text {
                "No reviews" => Some(SearchReview::NoReview),
                "Review required" => Some(SearchReview::Required),
                "Approved review" => Some(SearchReview::Approved),
                "Changes requested" => Some(SearchReview::ChangesRequested),
                "Reviewed by you" => Some(SearchReview::ReviewedByMe),
                "Not reviewed by you" => Some(SearchReview::NotReviewedByMe),
                "Awaiting review from you" => Some(SearchReview::AwaitingReview),
                _ => None,
            };
        }
        Chip::Sort => {
            v.sort = match text {
                "Newest" => Some(SearchSort::Newest),
                "Oldest" => Some(SearchSort::Oldest),
                "Most commented" => Some(SearchSort::MostCommented),
                "Least commented" => Some(SearchSort::LeastCommented),
                "Recently updated" => Some(SearchSort::RecentlyUpdated),
                "Least recently updated" => Some(SearchSort::LeastRecentlyUpdated),
                _ => None,
            };
        }
        Chip::Author => v.author = Some(text.to_string()),
        Chip::Assignee => v.assignee = Some(text.to_string()),
        Chip::Label => v.label = Some(text.to_string()),
    }
}

/// `patch` (SearchPanel.tsx:335-339) through the recorder.
fn patch_search(s: &mut App, f: impl FnOnce(&mut Search)) {
    let next = {
        let p = &s.github_panel;
        let mut next = p.search.clone();
        f(&mut next);
        next
    };
    apply_search_value(s, next);
}

/// `apply(v)` + the history rule (`createSearchHistoryRecorder.onChange`, list/model.ts:139-151):
/// every change is the last search; a filter-bearing search that is not the default joins the
/// history. The reference defers a chip-only change by 10 s (CHIP_ONLY_SAVE_DELAY_MS); this shell
/// records it at once (D-33 — no timer lane is needed for the evidence, and the visible history
/// popup is identical after the quiet period).
pub fn apply_search_value(s: &mut App, v: Search) {
    {
        let p = &mut s.github_panel;
        p.search = v.clone();
        p.typed = TextEdit::new(v.query.clone().unwrap_or_default());
        p.chip_menu = None;
        p.quick_menu = false;
        p.rev += 1;
    }
    let keep = filter_count(&v) > 0 && !same_search(&v, &default_search());
    if keep {
        let history = s.github_panel.persist.history.clone();
        s.github_panel.persist.history = with_search(&history, &v);
    }
    save_persist(s);
    reload_list(s);
}

fn apply_search(s: &mut App, text: &str) {
    let v = {
        let p = &s.github_panel;
        with_query(&p.search, text)
    };
    apply_search_value(s, v);
}

/// The chip's single-choice option list (`ChooserPopup mode="single"`, :171-211), rendered
/// in-card (D-21/D-34).
pub fn chip_options(p: &Panel) -> BTreeMap<&'static str, Vec<(String, String)>> {
    let mut out: BTreeMap<&'static str, Vec<(String, String)>> = BTreeMap::new();
    // State: the three texts (list/model.ts:59-63).
    out.insert(
        "state",
        [SearchState::Open, SearchState::Closed, SearchState::Merged]
            .iter()
            .map(|x| (state_text(*x).to_string(), state_text(*x).to_string()))
            .collect(),
    );
    // Review: popup shows `label ?? text` (:237).
    out.insert(
        "review",
        [
            SearchReview::NoReview,
            SearchReview::Required,
            SearchReview::Approved,
            SearchReview::ChangesRequested,
            SearchReview::ReviewedByMe,
            SearchReview::NotReviewedByMe,
            SearchReview::AwaitingReview,
        ]
        .iter()
        .map(|r| (review_label(*r).to_string(), review_label(*r).to_string()))
        .collect(),
    );
    out.insert(
        "sort",
        [
            SearchSort::Newest,
            SearchSort::Oldest,
            SearchSort::MostCommented,
            SearchSort::LeastCommented,
            SearchSort::RecentlyUpdated,
            SearchSort::LeastRecentlyUpdated,
        ]
        .iter()
        .map(|x| (sort_text(*x).to_string(), sort_text(*x).to_string()))
        .collect(),
    );
    // Author / Assignee / Label come from what the loaded rows carry (the reference pages them
    // through GraphQL — D-27).
    let mut authors: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for pr in p.items.iter() {
        if !pr.author.is_empty() && !authors.iter().any(|x| x == &pr.author) {
            authors.push(pr.author.clone());
        }
        for l in &pr.labels {
            if !labels.iter().any(|x| x == &l.name) {
                labels.push(l.name.clone());
            }
        }
    }
    let mut assignees: Vec<String> = Vec::new();
    if let Some(d) = p.details.as_ref() {
        for a in &d.assignees {
            if !assignees.iter().any(|x| x == a) {
                assignees.push(a.clone());
            }
        }
    }
    if assignees.is_empty() {
        assignees.push("@me".to_string());
    }
    out.insert("author", authors.iter().map(|a| (a.clone(), a.clone())).collect());
    out.insert("assignee", assignees.iter().map(|a| (a.clone(), a.clone())).collect());
    out.insert("label", labels.iter().map(|l| (l.clone(), l.clone())).collect());
    out
}

fn chip_menu(s: &App, k: &Kit) -> Option<El> {
    let chip = s.github_panel.chip_menu?;
    let t = theme::tokens();
    let options = chip_options(&s.github_panel);
    let list = options.get(chip.key()).cloned().unwrap_or_default();
    let current = chip_value(&s.github_panel.search, chip);
    let mut el = col()
        .key(format!("pr-chipmenu-{}", chip.key()))
        .role("listbox")
        .label(chip.title().to_string())
        .w(240.0)
        .shrink()
        .max_h(224.0)
        .radius(6.0)
        .padding(4.0)
        .gap(1.0)
        .fill(t.bg_popup)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
        .scroll(ScrollSpec::default());
    if list.is_empty() {
        // ChooserPopup's empty hint (`Nothing to show`, :494).
        el = el.child(
            text("Nothing to show")
                .key(format!("pr-chipmenu-{}-empty", chip.key()))
                .font(k.ty.small)
                .color(t.fg_muted)
                .label("Nothing to show"),
        );
    }
    for (label, _) in &list {
        let chosen = current.as_deref() == Some(label.as_str());
        let l = label.clone();
        el = el.child(
            row()
                .key(format!("pr-chip-{}-opt-{}", chip.key(), sanitize_key(label)))
                .role("option")
                .label(l.clone())
                .a11y_selected(chosen)
                .h(24.0)
                .shrink()
                .px(6.0)
                .radius(4.0)
                .items_center()
                .gap(6.0)
                .children((chip == Chip::Label).then(|| {
                    // LabelSwatch: the 16px colour square, radius 3 (ui/chips.tsx:49-52).
                    let hex = label_hex(&s.github_panel, &l);
                    row().w(16.0).h(16.0).shrink().radius(3.0).fill(gh_color(&hex))
                }))
                .child(text(l.clone()).font(k.ty.ui).color(t.fg_strong).label(l.clone()))
                .hover(t.bg_toolbar_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    let picked = l.clone();
                    patch_search(a, move |v| set_field(v, chip, &picked));
                }),
        );
    }
    Some(el)
}

/// A label's `#RRGGBB` as GitHub stores it (ui/chips.tsx:35).
pub fn label_hex(p: &Panel, name: &str) -> String {
    for pr in p.items.iter() {
        for l in &pr.labels {
            if l.name == name {
                return format!("#{}", l.color.trim_start_matches('#'));
            }
        }
    }
    "#ededed".to_string()
}

/// An sRGB colour from 0..=255 channels (rune's `Color` carries float fields; `theme.rs`
/// parses tokens the same way).
///
/// S-1 family fix (hotfix-17a): decode through `Color::srgb_u8` — the old struct literal stored
/// raw/255 in LINEAR fields (same bug as parse_hex), so `--gh-unread` #548af7 / `GH_TAG_FG_DARK`
/// #868a91 painted shifted. No test pins these values (plan §2/§1.5 — free sites).
pub fn rgba(r: u32, g: u32, b: u32) -> rune::Color {
    rune::Color::srgb_u8(r as u8, g as u8, b as u8)
}

/// `#RRGGBB` → a rune colour (unknown digits fall back to grey, like `labelForeground`'s NaN arm).
///
/// S-1 family fix (hotfix-17a): route via `rune::hex` (decode-on-entry, parity with `theme.rs`
/// and the API's CSS label colors); the 2-digit-fallback arm keeps the old grey default for
/// malformed values.
pub fn gh_color(hex: &str) -> rune::Color {
    if let Some(c) = rune::hex(hex) {
        return c;
    }
    let h = hex.trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("88"), 16).unwrap_or(136);
    rune::Color::srgb_u8(byte(0), byte(2), byte(4))
}

/// A DOM-safe key fragment.
pub fn sanitize_key(s: &str) -> String {
    let out: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    out.trim_matches('-').to_string()
}

/// `createSearchHistoryRecorder` + the reference's timers (list/model.ts:117-156), as pure data:
/// `(previous, pending)`. `record` mirrors onChange: every value saves as the last search; after
/// the first, a value with filters that is not the default enters the history at once when its
/// text changed, else a 10 s timer is armed (re-armed/cleared by later changes). `tick(elapsed)`
/// fires due timers. Used by the unit tests (the live panel records at once — D-33).
#[derive(Debug, Default)]
pub struct Recorder {
    pub previous: Option<Search>,
    /// ms left on the chip-only timer (None = nothing armed).
    pub pending: Option<f64>,
}

impl Recorder {
    pub fn on_change(&mut self, v: &Search) -> Option<Search> {
        let old = self.previous.replace(v.clone());
        self.pending = None;
        let Some(old) = old else { return None };
        if filter_count(v) == 0 || same_search(v, &default_search()) {
            return None;
        }
        if old.query == v.query {
            self.pending = Some(10_000.0);
            None
        } else {
            Some(v.clone())
        }
    }

    pub fn tick(&mut self, ms: f64) -> Option<Search> {
        match self.pending {
            Some(left) if left <= ms => {
                self.pending = None;
                self.previous.clone()
            }
            Some(left) => {
                self.pending = Some(left - ms);
                None
            }
            None => None,
        }
    }
}

/// `SearchTextField.showHistory` (:51-63): the last 10 searches rendered VERBATIM through
/// `searchHistoryText`; empty history = one disabled "Nothing to show" row. In-card list (D-21).
fn history_menu(s: &App, k: &Kit) -> Option<El> {
    if !s.github_panel.history_menu {
        return None;
    }
    let t = theme::tokens();
    let p = &s.github_panel;
    let mut el = col()
        .key("pr-history-menu")
        .role("menu")
        .label("Recent searches")
        .w(360.0)
        .shrink()
        .max_h(280.0)
        .radius(6.0)
        .padding(4.0)
        .gap(1.0)
        .fill(t.bg_popup)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
        .scroll(ScrollSpec::default());
    if p.persist.history.is_empty() {
        el = el.child(
            text("Nothing to show")
                .key("pr-history-empty")
                .role("menuitem")
                .aria_disabled(true)
                .font(k.ty.ui)
                .color(t.fg_faint)
                .label("Nothing to show"),
        );
    }
    for (i, h) in p.persist.history.iter().enumerate() {
        let text_value = search_history_text(h);
        let hv = h.clone();
        el = el.child(
            row()
                .key(format!("pr-history-{i}"))
                .role("menuitem")
                .label(text_value.clone())
                .h(24.0)
                .shrink()
                .px(6.0)
                .radius(4.0)
                .items_center()
                .child(text(text_value.clone()).font(k.ty.ui).color(t.fg_strong).truncate().label(text_value))
                .hover(t.bg_toolbar_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| apply_search_value(a, hv.clone())),
        );
    }
    Some(el)
}

/// `QuickFilterButton`'s menu (:89-99): header, the four filters (checkmark when the search equals
/// the filter exactly), then "Clear {count} Filters" rendered verbatim.
fn quick_menu(s: &App, k: &Kit) -> Option<El> {
    if !s.github_panel.quick_menu {
        return None;
    }
    let t = theme::tokens();
    let p = &s.github_panel;
    let mut el = col()
        .key("pr-quick-menu")
        .role("menu")
        .label("Quick Filters")
        .w(240.0)
        .shrink()
        .radius(6.0)
        .padding(4.0)
        .gap(1.0)
        .fill(t.bg_popup)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup);
    for (id, title, filter) in quick_filters(&p.login) {
        let checked = same_search(&p.search, &filter);
        let f = filter.clone();
        el = el.child(
            row()
                .key(format!("pr-quick-{id}"))
                .role("menuitem")
                .label(title.to_string())
                .checked(checked)
                .h(24.0)
                .shrink()
                .px(6.0)
                .radius(4.0)
                .items_center()
                .gap(6.0)
                .child(icon(&icons::CHECK, 12.0).color(if checked { t.accent } else { t.fg_faint }))
                .child(text(title.to_string()).font(k.ty.ui).color(t.fg_strong).label(title.to_string()))
                .hover(t.bg_toolbar_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| apply_search_value(a, f.clone())),
        );
    }
    let count = filter_count(&p.search);
    if count > 0 {
        el = el.child(
            row()
                .key("pr-quick-clear")
                .role("menuitem")
                .label(format!("Clear {count} Filters"))
                .h(24.0)
                .shrink()
                .px(6.0)
                .radius(4.0)
                .items_center()
                .child(
                    text(format!("Clear {count} Filters"))
                        .font(k.ty.ui)
                        .color(t.fg_strong)
                        .label(format!("Clear {count} Filters")),
                )
                .hover(t.bg_toolbar_hover)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| apply_search_value(a, Search::default())),
        );
    }
    Some(el)
}

/// The list body: the error state, an empty state, or the rows (ListPanel.tsx:115-155).
fn list_body(s: &App, k: &Kit) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    if let Some(e) = p.error.as_deref() {
        return col()
            .key("pr-list-error")
            .role("alert")
            .label("Can't load pull requests")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .gap(6.0)
            .child(
                text("Can't load pull requests")
                    .key("pr-error-title")
                    .font(k.ty.ui_medium)
                    .color(t.fg_strong)
                    .label("Can't load pull requests"),
            )
            .child(text(e.to_string()).key("pr-error-body").font(k.ty.small).color(t.danger).label(e.to_string()))
            .child(
                Button::new("Retry").variant(ButtonVariant::Ghost).on_press(reload_list).build(k).key("pr-error-retry"),
            );
    }
    if p.items.is_empty() {
        let (title, clear) = if p.loading {
            ("Loading\u{2026}".to_string(), false)
        } else if filter_count(&p.search) == 0 {
            (format!("No pull requests in {}", p.name), false)
        } else {
            ("No pull requests matching filters".to_string(), true)
        };
        let mut el = col()
            .key("pr-list-empty")
            .role("region")
            .label(title.clone())
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .gap(6.0)
            .child(text(title.clone()).key("pr-empty-title").font(k.ty.ui_medium).color(t.fg_strong).label(title));
        if clear {
            el = el.child(
                text("Clear filters")
                    .key("pr-empty-clear")
                    .role("button")
                    .font(k.ty.ui)
                    .color(t.link)
                    .label("Clear filters")
                    .hover(t.bg_toolbar_hover)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| apply_search_value(a, Search::default())),
            );
        }
        return el;
    }
    let mut list = col()
        .key("pr-rows")
        .role("listbox")
        .label("Pull requests")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .tab_index(0)
        .scroll(ScrollSpec::default());
    for pr in &p.items {
        list = list.child(pr_row(s, k, pr));
    }
    list
}

/// `PullRequestRow` (:78-131): line 1 = title (+ label icon) | state tag (+ counters), line 2 = the
/// info line. Enter / double-click opens it (`detail !== 2` single clicks only select, :144-148).
fn pr_row(s: &App, k: &Kit, pr: &ide_github::PullRequestSummary) -> El {
    let t = theme::tokens();
    let p = &s.github_panel;
    let selected = p.list_selection == Some(pr.number);
    let number = pr.number;
    let tag = state_tag_text(pr.state, pr.is_draft);
    let date = row_date(&pr.created_at, now_ms_f64());
    let info = info_line(pr.number, &date, (!pr.author.is_empty()).then_some(pr.author.as_str()));
    let mut left = row().key(format!("pr-row-{number}-left")).gap(6.0).items_center().grow(1.0).min_h(0.0);
    left = left.child(
        text(pr.title.clone())
            .key(format!("pr-row-{number}-title"))
            .font(k.ty.ui)
            .color(t.fg_strong)
            .truncate()
            .min_w(30.0)
            .grow(1.0)
            .label(pr.title.clone()),
    );
    if !pr.labels.is_empty() {
        left = left.child(
            row()
                .key(format!("pr-row-{number}-labels"))
                .role("button")
                .label(if pr.labels.len() == 1 { "Label".to_string() } else { "Labels".to_string() })
                .help(if pr.labels.len() == 1 { "Label".to_string() } else { "Labels".to_string() })
                .w(16.0)
                .h(16.0)
                .shrink()
                .center()
                .child(icon(&icons::BRANCH, 16.0).color(t.fg_icon)),
        );
    }
    let mut right = row().key(format!("pr-row-{number}-right")).gap(6.0).items_center().shrink();
    if let Some(tag) = tag {
        right = right.child(
            text(tag.to_string())
                .key(format!("pr-row-{number}-tag"))
                .font(k.ty.small)
                .color(rgba(0x86, 0x8a, 0x91))
                .label(tag.to_string()),
        );
    }
    right = right.child(
        text(format!("+{} -{}", pr.additions, pr.deletions))
            .key(format!("pr-row-{number}-stat"))
            .font(k.ty.small)
            .color(t.fg_muted)
            .label(format!("+{} -{}", pr.additions, pr.deletions)),
    );
    col()
        .key(format!("pr-row-{number}"))
        .role("option")
        .label(format!("#{number} {}", pr.title))
        .a11y_selected(selected)
        .w_full()
        .h(ROW_HEIGHT)
        .shrink()
        .pt(4.0)
        .pb(5.0)
        .pl(13.0)
        .pr(8.0)
        .fill(if selected { t.bg_tree_selected } else { t.bg_island })
        .child(
            row()
                .key(format!("pr-row-{number}-line"))
                .h(24.0)
                .shrink()
                .gap(6.0)
                .items_center()
                .child(left)
                .child(right),
        )
        .child(
            text(info.clone()).key(format!("pr-row-{number}-info")).font(k.ty.small).color(t.fg_secondary).label(info),
        )
        .hover(t.bg_tree_hover)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.github_panel.list_selection = Some(number);
            a.github_panel.rev += 1;
        })
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| open_pull_request(a, number))
        .on_key_preview(move |a: &mut App, ev: &KeyEvent, _tx| {
            if matches!(ev.key, Key::Enter) {
                open_pull_request(a, number);
                return true;
            }
            false
        })
}

fn now_ms_f64() -> f64 {
    stash::now_ms() as f64
}

// ---------------------------------------------------------------------------
// The `#N` details tab (details/DetailsPanel.tsx, simplified per the slice brief)

fn details_tab(s: &App, k: &Kit, number: u32) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    if let Some(e) = p.details_error.as_deref() {
        // :59-68 — the raw message (var(--danger)) + Retry.
        return col()
            .key("pr-details-error")
            .role("alert")
            .label("Can't load pull request")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .gap(6.0)
            .child(
                text(e.to_string()).key("pr-details-error-text").font(k.ty.small).color(t.danger).label(e.to_string()),
            )
            .child(
                Button::new("Retry")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| view_pull_request(a, number))
                    .build(k)
                    .key("pr-details-retry"),
            );
    }
    let Some(d) = p.details.as_ref().filter(|d| d.number == number) else {
        return col()
            .key("pr-details-loading")
            .role("status")
            .label("Loading\u{2026}")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .child(row().key("pr-details-spinner").w(16.0).h(16.0).shrink());
    };
    let state = d.state;
    let draft = d.is_draft;
    let url = d.url.clone();
    let mut el = col()
        .key("pr-details")
        .role("region")
        .label(format!("#{}", d.number))
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default());
    // The title row (:127-151): title + the `#N` link (--fg-secondary, tooltip "View in browser")
    // + the state pill only when it is not OPENED.
    let mut title_row = row().key("pr-details-title-row").w_full().shrink().gap(6.0).items_center().padding(14.0);
    title_row = title_row.child(
        text(d.title.clone())
            .key("pr-details-title")
            .font(k.ty.ui_medium)
            .color(t.fg_strong)
            .grow(1.0)
            .min_w(30.0)
            .truncate()
            .label(d.title.clone()),
    );
    let num = format!("#{}", d.number);
    title_row = title_row.child(
        text(num.clone())
            .key("pr-details-number")
            .role("link")
            .font(k.ty.ui)
            .color(t.link)
            .help("View in browser".to_string())
            .label(num)
            .on_press({
                let link = url.clone();
                move |a: &mut App, tx: &mut rune::Tx| open_url(a, tx, &link)
            }),
    );
    if let Some(tag) = details_state_tag(state, draft) {
        title_row = title_row.child(
            text(tag.to_string())
                .key("pr-details-tag")
                .font(k.ty.small)
                .color(rgba(0x86, 0x8a, 0x91))
                .label(tag.to_string()),
        );
    }
    el = el.child(title_row);
    // Branch chips: the reference shows them through the head BranchWidget (`{base} ← {head}`
    // footer note, BranchWidget.tsx:36-98) — the details pane carries the same pair.
    el = el.child(
        row()
            .key("pr-details-branches")
            .w_full()
            .shrink()
            .gap(6.0)
            .items_center()
            .pl(16.0)
            .child(branch_chip(k, &d.base_ref, false))
            .child(text("\u{2190}".to_string()).font(k.ty.ui).color(t.fg_secondary).label("\u{2190}"))
            .child(branch_chip(k, &d.head_ref, d.head_ref == s.engine.branch_label())),
    );
    // Author + created + updated (:129-143's neighbourhood, rendered as the info line).
    let info = info_line(
        d.number,
        &row_date(&d.created_at, now_ms_f64()),
        (!d.author.is_empty() && d.author != "ghost").then_some(d.author.as_str()),
    );
    el =
        el.child(text(info.clone()).key("pr-details-info").font(k.ty.small).color(t.fg_secondary).pl(16.0).label(info));
    if let Some(body) = (!d.body.trim().is_empty()).then(|| d.body.trim().to_string()) {
        el = el.child(
            text(body.clone()).key("pr-details-body").font(k.ty.ui).color(t.fg_strong).pl(16.0).pr(16.0).label(body),
        );
    }
    // Labels (gh pr view carries them).
    if !d.labels.is_empty() {
        let mut chips = row().key("pr-details-labels").gap(4.0).items_center().pl(16.0).shrink().wrap();
        for (name, color) in &d.labels {
            chips = chips.child(
                text(name.clone())
                    .key(format!("pr-details-label-{}", sanitize_key(name)))
                    .font(k.ty.small)
                    .color(gh_color(&format!("#{color}")))
                    .label(name.clone()),
            );
        }
        el = el.child(chips);
    }
    // Status section lines we can answer from `gh pr view` (g15 rows 73-82): conflicts, checks,
    // reviewers. The GraphQL-only lines (required-review count / restriction) register DEFER.
    if d.mergeable == "CONFLICTING" {
        // "Branch has conflicts that must be resolved" (StatusSection.tsx:141-170).
        el = el.child(status_line(
            k,
            "pr-details-conflicts",
            "Branch has conflicts that must be resolved",
            t.danger,
            &icons::WARNING,
        ));
    }
    for (name, status, _url) in d.checks.iter() {
        let (glyph, color) = match *status {
            "success" => (&icons::CHECK as &rune::Icon, t.success),
            "failed" => (&icons::STATUS_ERROR, t.danger),
            _ => (&icons::STATUS_INFO, t.fg_secondary),
        };
        el = el.child(status_line(k, &format!("pr-details-check-{}", sanitize_key(name)), name, color, glyph));
    }
    if !d.reviewers.is_empty() {
        let mut r = row().key("pr-details-reviewers").gap(6.0).items_center().pl(16.0).shrink();
        for (login, state) in &d.reviewers {
            r = r.child(
                text(format!("{login}: {state}"))
                    .key(format!("pr-details-reviewer-{}", sanitize_key(login)))
                    .font(k.ty.small)
                    .color(t.fg_secondary)
                    .label(format!("{login}: {state}")),
            );
        }
        el = el.child(r);
    }
    // The changes list (:161-191) as file rows: `gh pr view --json files` carries them.
    let mut files = col().key("pr-details-files").role("tree").label("Changes").w_full().shrink().gap(1.0).pl(16.0);
    if d.files.is_empty() {
        // "Pull request does not contain any changes" (ChangesTree.tsx:145-150).
        files = files.child(
            text("Pull request does not contain any changes")
                .key("pr-details-files-empty")
                .font(k.ty.small)
                .color(t.fg_faint)
                .label("Pull request does not contain any changes"),
        );
    }
    for (path, kind, plus, minus) in &d.files {
        let color = match kind.as_str() {
            "ADDED" | "COPIED" => t.success,
            "DELETED" | "REMOVED" => t.danger,
            _ => t.fg_strong,
        };
        files = files.child(
            row()
                .key(format!("pr-details-file-{}", sanitize_key(path)))
                .role("treeitem")
                .label(path.clone())
                .h(22.0)
                .shrink()
                .gap(6.0)
                .items_center()
                .child(icon(&icons::EDIT, 14.0).color(t.fg_muted))
                .child(text(path.clone()).font(k.ty.small).color(color).truncate().label(path.clone()))
                .child(
                    text(format!("+{plus} -{minus}"))
                        .font(k.ty.small)
                        .color(t.fg_muted)
                        .label(format!("+{plus} -{minus}")),
                ),
        );
    }
    el = el.child(files);
    // The actions row (slice brief: Open in Browser / Checkout / Create).
    let n = d.number;
    el = el.child(
        row()
            .key("pr-details-actions")
            .w_full()
            .shrink()
            .gap(8.0)
            .pl(14.0)
            .pb(12.0)
            .items_center()
            .child(
                theme::dialog_button("View Pull Request in Browser")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |a: &mut App, tx: &mut rune::Tx| open_url(a, tx, &url.clone()))
                    .build(k)
                    .key("pr-details-open-browser"),
            )
            .child(
                theme::dialog_button("Checkout Branch")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        checkout_pr(a, n);
                    })
                    .build(k)
                    .key("pr-details-checkout"),
            )
            .child(
                theme::dialog_button("Create Pull Request\u{2026}")
                    .variant(ButtonVariant::Ghost)
                    .on_press(open_create)
                    .build(k)
                    .key("pr-details-create"),
            ),
    );
    el
}

/// `BranchChip` (ui/chips.tsx:55-62): the branch icon + the name (current = the checked-out icon).
fn branch_chip(k: &Kit, name: &str, current: bool) -> El {
    let t = theme::tokens();
    row()
        .key(format!("pr-branch-{}", sanitize_key(name)))
        .help(name.to_string())
        .h(24.0)
        .shrink()
        .px(6.0)
        .radius(4.0)
        .gap(4.0)
        .items_center()
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_button)
        .child(icon(if current { &icons::CURRENT_BRANCH } else { &icons::BRANCH }, 16.0).color(t.fg_icon))
        .child(text(name.to_string()).font(k.ty.small).color(t.fg_strong).label(name.to_string()))
}

fn status_line(k: &Kit, key: &str, text_value: &str, color: rune::Color, glyph: &'static rune::Icon) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("status")
        .label(text_value.to_string())
        .w_full()
        .shrink()
        .pl(16.0)
        .gap(8.0)
        .items_center()
        .child(icon(glyph, 16.0).color(color))
        .child(text(text_value.to_string()).font(k.ty.small).color(t.fg_secondary).label(text_value.to_string()))
}

/// `numberDialog("Checkout Pull Request")` (`ui/dialogs.tsx:92-132`): width 360, the label, the
/// monospace input (placeholder "#123"), OK (default, disabled unless an integer > 0 with a
/// leading "#" stripped) / Cancel.
pub fn checkout_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.github_panel.checkout_dialog.as_ref()?;
    let t = theme::tokens();
    let text_value = d.text.clone();
    let parsed = checkout_number(&text_value);
    let children = vec![
        text("Pull request number:")
            .key("checkout-label")
            .font(k.ty.small)
            .color(t.fg_secondary)
            .label("Pull request number:"),
        TextInput::new(d)
            .label("Pull request number")
            .placeholder("#123")
            .plain()
            .width(None)
            .autofocus()
            .on_edit(|a: &mut App| match &mut a.github_panel.checkout_dialog {
                Some(x) => x,
                None => &mut a.search,
            })
            .on_submit(checkout_ok)
            .build(k)
            .key("checkout-number"),
    ];
    let footer = vec![
        theme::dialog_button("OK")
            .variant(ButtonVariant::Submit)
            .disabled(parsed.is_none())
            .on_press(checkout_ok)
            .build(k)
            .key("checkout-ok"),
        theme::dialog_button("Cancel")
            .variant(ButtonVariant::Ghost)
            .on_press(checkout_close)
            .build(k)
            .key("checkout-cancel"),
    ];
    let card = col()
        .key("checkout-dialog")
        .role("dialog")
        .label("Checkout Pull Request")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .child(
            col()
                .key("checkout-dialog-card")
                .w(360.0)
                .shrink()
                .gap(8.0)
                .padding(14.0)
                // Hotfix-14 AUDIT #10: centered titled dialog card → --radius-dialog 10
                // (tokens.css:270); this one carried a literal 6.0 — same lane, same ruling.
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text("Checkout Pull Request")
                        .key("checkout-title")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("Checkout Pull Request"),
                )
                .children(children)
                .child(row().gap(8.0).mt(4.0).children(footer)),
        )
        .on_press(checkout_close);
    Some(card)
}

/// The dialog's OK rule (:110-113): a leading `#` is stripped, the value must be an integer > 0.
pub fn checkout_number(text_value: &str) -> Option<u32> {
    let t = text_value.trim().strip_prefix('#').unwrap_or(text_value.trim());
    t.parse::<u32>().ok().filter(|n| *n > 0)
}

fn checkout_ok(a: &mut App, _tx: &mut rune::Tx) {
    let n = a.github_panel.checkout_dialog.as_ref().and_then(|d| checkout_number(&d.text));
    a.github_panel.checkout_dialog = None;
    a.github_panel.rev += 1;
    if let Some(n) = n {
        checkout_pr(a, n);
    }
}

fn checkout_close(a: &mut App) {
    a.github_panel.checkout_dialog = None;
    a.github_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// The New Pull Request tab (create/)

fn create_tab(s: &App, k: &Kit) -> El {
    let p = &s.github_panel;
    let t = theme::tokens();
    let Some(c) = p.create.as_ref() else {
        return col().key("pr-create-empty").role("region").label("New Pull Request").grow(1.0).min_h(0.0);
    };
    if let Some(e) = c.init_error.as_deref() {
        // :58-72 — centred error + Retry (resetCreate + initCreate).
        return col()
            .key("pr-create-init-error")
            .role("alert")
            .label(e.to_string())
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .gap(6.0)
            .child(text(e.to_string()).key("pr-create-error").font(k.ty.small).color(t.danger).label(e.to_string()))
            .child(
                Button::new("Retry")
                    .variant(ButtonVariant::Ghost)
                    .on_press(init_create_retry)
                    .build(k)
                    .key("pr-create-retry"),
            );
    }
    if !c.ready {
        return col()
            .key("pr-create-loading")
            .role("status")
            .label("Loading\u{2026}")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .child(row().key("pr-create-spinner").w(14.0).h(14.0).shrink());
    }
    let mut el = col()
        .key("pr-create")
        .role("region")
        .label(format!("New Pull Request at {}", p.display_name()))
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default());
    // The direction selector (:51-64): base ← head, each a link dropdown.
    let base_text = c.base.clone().unwrap_or_else(|| "Select\u{2026}".to_string());
    let head_text = c.head.clone().unwrap_or_else(|| "Select\u{2026}".to_string());
    el = el.child(
        row()
            .key("pr-create-direction")
            .w_full()
            .shrink()
            .gap(6.0)
            .items_center()
            .padding(12.0)
            .child(
                row()
                    .key("pr-create-base")
                    .role("button")
                    .label(base_text.clone())
                    .help("Base branch".to_string())
                    .min_h(24.0)
                    .shrink()
                    .px(6.0)
                    .radius(4.0)
                    .gap(4.0)
                    .items_center()
                    .child(text(base_text.clone()).font(k.ty.ui).color(t.link).label(base_text))
                    .child(icon(&icons::CHEVRON_DOWN, 12.0).color(t.fg_icon))
                    .hover(t.bg_toolbar_hover)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.github_panel;
                        if let Some(c) = p.create.as_mut() {
                            c.base_menu = !c.base_menu;
                            c.head_menu = false;
                        }
                        p.rev += 1;
                    }),
            )
            .child(text("\u{2190}".to_string()).font(k.ty.ui).color(t.fg_secondary).label("\u{2190}"))
            .child(
                row()
                    .key("pr-create-head")
                    .role("button")
                    .label(head_text.clone())
                    .help("Head branch".to_string())
                    .min_h(24.0)
                    .shrink()
                    .px(6.0)
                    .radius(4.0)
                    .gap(4.0)
                    .items_center()
                    .child(text(head_text.clone()).font(k.ty.ui).color(t.link).label(head_text))
                    .child(icon(&icons::CHEVRON_DOWN, 12.0).color(t.fg_icon))
                    .hover(t.bg_toolbar_hover)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.github_panel;
                        if let Some(c) = p.create.as_mut() {
                            c.head_menu = !c.head_menu;
                            c.base_menu = false;
                        }
                        p.rev += 1;
                    }),
            ),
    );
    if c.base_menu {
        el = el.child(branch_menu(
            k,
            "base",
            &c.base_options.iter().map(|x| (x.clone(), false)).collect::<Vec<_>>(),
            c.base.as_deref(),
        ));
    }
    if c.head_menu {
        el = el.child(branch_menu(k, "head", &c.head_options, c.head.as_deref()));
    }
    // The commits/changes header (:64-92): `Changes` for 1 commit else `Changes from`, the
    // dropdown link (`1 commit` / `{n} commits`), the arrows.
    let commits_title = if c.commits.len() == 1 { "Changes" } else { "Changes from" };
    let count_label = if c.commits.is_empty() {
        "Pull request does not contain any commits".to_string()
    } else if c.commits.len() == 1 {
        "1 commit".to_string()
    } else {
        format!("{} commits", c.commits.len())
    };
    el = el.child(
        row()
            .key("pr-create-commits")
            .w_full()
            .shrink()
            .min_h(28.0)
            .gap(4.0)
            .items_center()
            .pl(12.0)
            .child(
                text(commits_title.to_string())
                    .key("pr-create-commits-title")
                    .font(k.ty.ui_medium)
                    .color(t.fg_strong)
                    .label(commits_title.to_string()),
            )
            .child(
                text(count_label.clone())
                    .key("pr-create-commits-count")
                    .role("button")
                    .font(k.ty.ui)
                    .color(t.link)
                    .label(count_label)
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.github_panel;
                        if let Some(c) = p.create.as_mut() {
                            c.commit_index = if c.commit_index < 0 { 0 } else { -1 };
                        }
                        p.rev += 1;
                    }),
            )
            .children((c.commits.len() > 1 && c.commit_index >= 0).then(|| {
                row()
                    .key("pr-create-next-commit")
                    .role("button")
                    .label("Next Commit".to_string())
                    .help("Next Commit".to_string())
                    .w(20.0)
                    .h(20.0)
                    .shrink()
                    .center()
                    .child(icon(&icons::ARROW_DOWN, 14.0).color(t.fg_muted))
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.github_panel;
                        if let Some(c) = p.create.as_mut() {
                            c.commit_index = (c.commit_index + 1).min(c.commits.len() as i32 - 1);
                        }
                        p.rev += 1;
                    })
            }))
            .children((c.commits.len() > 1 && c.commit_index > 0).then(|| {
                row()
                    .key("pr-create-prev-commit")
                    .role("button")
                    .label("Previous Commit".to_string())
                    .help("Previous Commit".to_string())
                    .w(20.0)
                    .h(20.0)
                    .shrink()
                    .center()
                    .child(icon(&icons::ARROW_UP, 14.0).color(t.fg_muted))
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.github_panel;
                        if let Some(c) = p.create.as_mut() {
                            c.commit_index = (c.commit_index - 1).max(0);
                        }
                        p.rev += 1;
                    })
            })),
    );
    // The selected commit line (:138-158).
    if c.commit_index >= 0 {
        if let Some((id, subject)) = c.commits.get(c.commit_index as usize) {
            el = el.child(
                row()
                    .key("pr-create-commit")
                    .w_full()
                    .shrink()
                    .gap(6.0)
                    .items_center()
                    .pl(12.0)
                    .child(text(id.clone()).font(k.ty.mono).color(t.fg_muted).label(id.clone()))
                    .child(text(subject.clone()).font(k.ty.ui).color(t.fg_strong).truncate().label(subject.clone())),
            );
        }
    }
    // Title + description (:104-135).
    el = el.child(
        TextInput::new(&c.title)
            .label("Title")
            .placeholder("Title")
            .plain()
            .width(None)
            .on_edit(|a: &mut App| match &mut a.github_panel.create {
                Some(x) => &mut x.title,
                None => &mut a.search,
            })
            .build(k)
            .key("pr-create-title"),
    );
    el = el.child(
        TextInput::new(&c.description)
            .label("Description")
            .placeholder("Description")
            .plain()
            .width(None)
            .on_edit(|a: &mut App| match &mut a.github_panel.create {
                Some(x) => &mut x.description,
                None => &mut a.search,
            })
            .build(k)
            .key("pr-create-description"),
    );
    // Draft checkbox (the slice's field list; the reference keeps draft behind the option
    // button's "Create Draft Pull Request" row, CreatePanel.tsx:236 — D-31).
    el = el.child(draft_checkbox(k, c.draft));
    // The status line (:184-228) + the Create option button (:230-263).
    if let Some(line) = status_line_create(s, k) {
        el = el.child(line);
    }
    let enabled = can_create(c);
    el = el.child(
        row()
            .key("pr-create-footer")
            .w_full()
            .shrink()
            .gap(10.0)
            .items_center()
            .padding(10.0)
            .child(
                theme::dialog_button("Create Pull Request")
                    .variant(ButtonVariant::Submit)
                    .disabled(!enabled)
                    .on_press(create_submit)
                    .build(k)
                    .key("pr-create-submit"),
            )
            .child(
                theme::dialog_button("Create Draft Pull Request")
                    .variant(ButtonVariant::Ghost)
                    .disabled(!enabled)
                    .on_press(create_draft_submit)
                    .build(k)
                    .key("pr-create-draft-submit"),
            ),
    );
    el
}

fn init_create_retry(a: &mut App) {
    let p = &mut a.github_panel;
    p.create = Some(CreateForm::blank());
    p.rev += 1;
    init_create(a);
}

fn draft_checkbox(k: &Kit, checked: bool) -> El {
    let t = theme::tokens();
    row()
        .key("pr-create-draft")
        .role("checkbox")
        .label("Create as draft")
        .checked(checked)
        .gap(6.0)
        .items_center()
        .h(20.0)
        .shrink()
        .pl(12.0)
        .child(icon(&icons::CHECK, 14.0).color(if checked { t.accent } else { t.fg_faint }))
        .child(text("Create as draft").font(k.ty.ui).color(t.fg_strong).label("Create as draft"))
        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
            let p = &mut a.github_panel;
            if let Some(c) = p.create.as_mut() {
                c.draft = !c.draft;
            }
            p.rev += 1;
        })
}

/// The in-card branch chooser (D-21/D-34): the head popup shows the Local then Remote sections.
fn branch_menu(k: &Kit, which: &'static str, options: &[(String, bool)], current: Option<&str>) -> El {
    let t = theme::tokens();
    let mut el = col()
        .key(format!("pr-create-{which}-menu"))
        .role("listbox")
        .label(if which == "base" { "Base branch" } else { "Head branch" })
        .w(300.0)
        .shrink()
        .max_h(340.0)
        .radius(6.0)
        .padding(4.0)
        .gap(1.0)
        .fill(t.bg_popup)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
        .scroll(ScrollSpec::default());
    let mut last_section: Option<bool> = None;
    for (name, remote) in options {
        if which == "head" && Some(*remote) != last_section {
            last_section = Some(*remote);
            let label = if *remote { "Remote" } else { "Local" };
            el = el.child(
                text(label.to_string())
                    .key(format!("pr-create-{which}-section-{}", label.to_lowercase()))
                    .font(k.ty.small)
                    .color(t.fg_muted)
                    .label(label.to_string()),
            );
        }
        let chosen = current == Some(name.as_str());
        let n = name.clone();
        let r = *remote;
        let w = which;
        el = el.child(
            row()
                .key(format!("pr-create-{which}-opt-{}", sanitize_key(name)))
                .role("option")
                .label(n.clone())
                .a11y_selected(chosen)
                .h(24.0)
                .shrink()
                .px(6.0)
                .radius(4.0)
                .gap(4.0)
                .items_center()
                .child(
                    icon(if chosen && w == "head" { &icons::CURRENT_BRANCH } else { &icons::BRANCH }, 16.0)
                        .color(t.fg_icon),
                )
                .child(text(n.clone()).font(k.ty.ui).color(t.fg_strong).truncate().label(n.clone()))
                .hover(t.bg_toolbar_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    let p = &mut a.github_panel;
                    let Some(c) = p.create.as_mut() else { return };
                    if w == "base" {
                        c.base = Some(n.clone());
                        c.base_menu = false;
                    } else {
                        c.head = Some(n.clone());
                        c.head_menu = false;
                        let _ = r;
                    }
                    p.rev += 1;
                    recheck_create(a);
                }),
        );
    }
    el
}

impl CreateForm {
    /// `generateTitle` auto-fill (store.ts:163-172 + CreatePanel behavior 12): the only
    /// commit's subject, else the head branch name — applied while the user has not edited
    /// the field (its text still equals the last auto value, or is blank).
    pub fn apply_auto_title(&mut self, head: &str) {
        let text = self.title.text.clone();
        if !(text.trim().is_empty() || text == self.auto_title) {
            return;
        }
        let next = generate_title(&self.commits, head);
        self.auto_title = next.clone();
        // IN-PLACE: the TextInput hosts this very TextEdit (replacing it desyncs the field).
        self.title.text = next;
    }
}

/// Re-runs the branch check + title after a direction change (`refreshBranchesState`).
pub fn recheck_create(s: &mut App) {
    let dir = {
        let p = &s.github_panel;
        (p.create.as_ref()).and_then(|c| Some((c.base.clone()?, c.head.clone()?)))
    };
    let Some((base, head)) = dir else { return };
    let range = format!("origin/{base}..{head}");
    let (commits, check) = match s.engine.vcs_log(&log_query_for(&range)) {
        Ok(list) => (
            list.iter().map(|cm| (cm.id.chars().take(7).collect(), cm.summary.clone())).collect::<Vec<_>>(),
            Some(check_branches(&[], &base, &head, None)),
        ),
        Err(e) => (Vec::new(), Some(Check::Error(e))),
    };
    let real = match &check {
        Some(Check::Error(e)) => Some(Check::Error(e.clone())),
        _ => Some(check_branches(&commits, &base, &head, None)),
    };
    let remotes: Vec<(String, bool, Option<String>, Option<String>)> = s
        .engine
        .vcs_branches()
        .unwrap_or_default()
        .iter()
        .map(|b| (b.name.clone(), b.remote, b.upstream.clone(), (!b.commit.is_empty()).then(|| b.commit.clone())))
        .collect();
    let remote_names: Vec<String> = s.github_panel.remotes.iter().map(|r| r.remote.clone()).collect();
    let p = &mut s.github_panel;
    if let Some(c) = p.create.as_mut() {
        c.commits = commits;
        c.check = real;
        c.commit_index = -1;
        c.apply_auto_title(&head);
        c.needs_push_state(&remotes, &remote_names);
    }
    p.rev += 1;
}

/// The create status line (`CreatePanel.tsx:184-228`, verbatim texts).
fn status_line_create(s: &App, k: &Kit) -> Option<El> {
    let c = s.github_panel.create.as_ref()?;
    let t = theme::tokens();
    let mut rows: Vec<El> = Vec::new();
    let check_line: Option<String> = match &c.check {
        None | Some(Check::Loading) | Some(Check::Ok) => None,
        Some(Check::Error(_)) => Some("Failed to check pull request branches".to_string()),
        Some(Check::AlreadyExists(_)) => Some("Pull request already exists".to_string()),
        Some(Check::NoChanges { base, head }) => Some(format!("No changes between '{base}' and '{head}'")),
    };
    if let Some(text_value) = check_line {
        rows.push(
            row()
                .key("pr-create-status-check")
                .role("status")
                .label(text_value.to_string())
                .w_full()
                .shrink()
                .gap(4.0)
                .items_center()
                .child(icon(&icons::STATUS_ERROR, 16.0).color(t.danger))
                .child(
                    text(text_value.to_string()).font(k.ty.small).color(t.fg_secondary).label(text_value.to_string()),
                ),
        );
    }
    if let Some(label) = c.creation.as_ref().and_then(|x| x.label()) {
        rows.push(
            row()
                .key("pr-create-status-progress")
                .role("status")
                .label(label.to_string())
                .w_full()
                .shrink()
                .gap(4.0)
                .items_center()
                .child(row().w(14.0).h(14.0).shrink())
                .child(text(label.to_string()).font(k.ty.small).color(t.fg_secondary).label(label.to_string())),
        );
    }
    if let Some(Creation::Error(e)) = &c.creation {
        rows.push(
            row()
                .key("pr-create-status-error")
                .role("status")
                .label(format!("Failed to create a pull request: {e}"))
                .w_full()
                .shrink()
                .gap(4.0)
                .items_center()
                .child(icon(&icons::STATUS_ERROR, 16.0).color(t.danger))
                .child(
                    text(format!("Failed to create a pull request: {e}"))
                        .font(k.ty.small)
                        .color(t.danger)
                        .label(format!("Failed to create a pull request: {e}")),
                ),
        );
    }
    if rows.is_empty() {
        return None;
    }
    Some(
        col().key("pr-create-status").role("status").label("Status").w_full().shrink().gap(2.0).pl(12.0).children(rows),
    )
}

/// `createFromForm(draft)` (`create/store.ts:408-441`): collect → push when the head has no
/// target (`remoteBranchNameDialog` first) → create.
pub fn create_submit(a: &mut App) {
    create_run(a, a.github_panel.create.as_ref().is_some_and(|c| c.draft));
}

pub fn create_draft_submit(a: &mut App) {
    create_run(a, true);
}

fn create_run(a: &mut App, draft: bool) {
    let ok = a.github_panel.create.as_ref().is_some_and(can_create);
    if !ok {
        return;
    }
    {
        let p = &mut a.github_panel;
        let Some(c) = p.create.as_mut() else { return };
        c.draft = draft;
        // Push needed? (`pushTarget`/`needsPush`, create/model.ts:160-175): with no upstream on
        // the head remote the reference asks for the remote branch name (RemoteBranchDialog).
        if c.needs_push {
            let head = c.head.clone().unwrap_or_default();
            c.push_dialog = Some(TextEdit::new(worktree::clean_up_branch_name(&head)));
            c.creation = Some(Creation::Collecting);
            p.rev += 1;
            return;
        }
        c.creation = Some(Creation::Creating);
        p.rev += 1;
    }
    let Some(pr) = build_create(a) else { return };
    let base = pr.base.clone();
    start_stream(a, "Creating a pull request", StreamKind::Create { base }, Some(pr));
}

/// The New Remote Branch dialog (`RemoteBranchDialog.tsx:13-50`): title, "Remote branch name:",
/// the prefilled sanitized input, the comment line, OK (disabled while blank) / Cancel, width 420.
pub fn remote_branch_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.github_panel.create.as_ref()?.push_dialog.as_ref()?;
    let t = theme::tokens();
    let blank = d.text.trim().is_empty();
    let card = col()
        .key("remote-branch-dialog")
        .role("dialog")
        .label("New Remote Branch for Pull Request")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .child(
            col()
                .key("remote-branch-dialog-card")
                .w(420.0)
                .shrink()
                .gap(8.0)
                .padding(14.0)
                // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text("New Remote Branch for Pull Request")
                        .key("remote-branch-title")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("New Remote Branch for Pull Request"),
                )
                .child(
                    text("Remote branch name:")
                        .key("remote-branch-label")
                        .font(k.ty.small)
                        .color(t.fg_secondary)
                        .label("Remote branch name:"),
                )
                .child(
                    TextInput::new(d)
                        .label("Remote branch name")
                        .plain()
                        .width(None)
                        .autofocus()
                        // cleanUpBranchNameOnTyping (:20-25): illegal chars drop, spaces become "-".
                        .on_edit(|a: &mut App| match &mut a.github_panel.create {
                            Some(x) => x.push_dialog.as_mut().unwrap_or(&mut x.title),
                            None => &mut a.search,
                        })
                        .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                            if matches!(ev.key, Key::Escape) {
                                push_dialog_cancel(a);
                                return true;
                            }
                            false
                        })
                        .build(k)
                        .key("remote-branch-name"),
                )
                .child(
                    text("Your changes will be pushed to the remote repository to create the pull request")
                        .key("remote-branch-comment")
                        .font(k.ty.small)
                        .color(t.fg_secondary)
                        .label("Your changes will be pushed to the remote repository to create the pull request"),
                )
                .child(
                    row()
                        .gap(8.0)
                        .mt(4.0)
                        .child(
                            theme::dialog_button("OK")
                                .variant(ButtonVariant::Submit)
                                .disabled(blank)
                                .on_press(push_dialog_ok)
                                .build(k)
                                .key("remote-branch-ok"),
                        )
                        .child(
                            theme::dialog_button("Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_press(push_dialog_cancel)
                                .build(k)
                                .key("remote-branch-cancel"),
                        ),
                ),
        )
        .on_press(push_dialog_cancel);
    Some(card)
}

fn push_dialog_ok(a: &mut App) {
    let (branch, target, remote) = {
        let Some(c) = a.github_panel.create.as_mut() else { return };
        let Some(d) = c.push_dialog.as_ref() else { return };
        let target = worktree::clean_up_branch_name(&d.text);
        if target.is_empty() {
            return;
        }
        let branch = c.head.clone().unwrap_or_default();
        c.push_dialog = None;
        c.creation = Some(Creation::Pushing);
        (
            branch,
            target,
            a.github_panel.remotes.first().map(|r| r.remote.clone()).unwrap_or_else(|| "origin".to_string()),
        )
    };
    a.github_panel.rev += 1;
    start_stream(a, "Pushing a pull request branch", StreamKind::Push { branch, remote, target }, None);
}

fn push_dialog_cancel(a: &mut App) {
    if let Some(c) = a.github_panel.create.as_mut() {
        c.push_dialog = None;
        c.creation = None;
    }
    a.github_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// Overlay + the open-url evidence hook

/// Hosts the modal cards (the W10 `overlay` mount point in `app::view`).
pub fn overlay(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if s.route != crate::app::Route::Workbench {
        return;
    }
    if let Some(el) = checkout_card(s, k) {
        layer.push(el);
    }
    if let Some(el) = remote_branch_card(s, k) {
        layer.push(el);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: Option<SearchState>) -> Search {
        Search { state: v, ..Search::default() }
    }

    #[test]
    fn filter_counts_set_fields_including_the_text() {
        // data/model.ts:86-88 — "the text counts as one".
        assert_eq!(filter_count(&Search::default()), 0);
        assert_eq!(filter_count(&s(Some(SearchState::Open))), 1);
        let v = Search {
            query: Some("bug".into()),
            state: Some(SearchState::Closed),
            author: Some("ann".into()),
            sort: Some(SearchSort::Newest),
            ..Search::default()
        };
        assert_eq!(filter_count(&v), 4);
        // An empty string is not "set".
        assert_eq!(filter_count(&Search { author: Some(String::new()), ..Search::default() }), 0);
    }

    #[test]
    fn state_open_differs_from_absent_state() {
        // Chip patches delete undefined keys so `{state:"OPEN"}` and `{}` are distinct
        // (SearchPanel.tsx:335-339, list/model.ts:46).
        assert!(!same_search(&s(Some(SearchState::Open)), &s(None)));
        assert!(same_search(&s(Some(SearchState::Open)), &s(Some(SearchState::Open))));
    }

    #[test]
    fn search_terms_are_ordered_and_parenthesised() {
        // data/model.ts:61-72.
        let v = Search {
            query: Some("a OR b".into()),
            state: Some(SearchState::Merged),
            assignee: Some("me".into()),
            review_state: Some(SearchReview::NoReview),
            author: Some("ann".into()),
            label: Some("bug fix".into()),
            sort: Some(SearchSort::LeastRecentlyUpdated),
        };
        assert_eq!(
            search_terms(&v).unwrap(),
            "(a OR b) is:merged assignee:me review:none author:ann label:\"bug fix\" sort:updated-asc"
        );
        assert_eq!(search_terms(&Search::default()), None);
    }

    #[test]
    fn review_and_sort_term_tables_verbatim() {
        // data/model.ts:66-83, the seven review terms and six sort terms.
        let reviews = [
            SearchReview::NoReview,
            SearchReview::Required,
            SearchReview::Approved,
            SearchReview::ChangesRequested,
            SearchReview::ReviewedByMe,
            SearchReview::NotReviewedByMe,
            SearchReview::AwaitingReview,
        ];
        let want = [
            "review:none",
            "review:required",
            "review:approved",
            "review:changes-requested",
            "reviewed-by:@me",
            "-reviewed-by:@me",
            "review-requested:@me",
        ];
        for (r, w) in reviews.iter().zip(want) {
            assert_eq!(review_term(*r), w);
        }
        let sorts = [
            SearchSort::Newest,
            SearchSort::Oldest,
            SearchSort::MostCommented,
            SearchSort::LeastCommented,
            SearchSort::RecentlyUpdated,
            SearchSort::LeastRecentlyUpdated,
        ];
        let swant = [
            "sort:created-desc",
            "sort:created-asc",
            "sort:comments-desc",
            "sort:comments-asc",
            "sort:updated-desc",
            "sort:updated-asc",
        ];
        for (r, w) in sorts.iter().zip(swant) {
            assert_eq!(sort_term(*r), w);
        }
        // The popup labels that differ from the chip text (:65-73).
        assert_eq!(review_text(SearchReview::ReviewedByMe), "Reviewed");
        assert_eq!(review_label(SearchReview::ReviewedByMe), "Reviewed by you");
        assert_eq!(review_label(SearchReview::AwaitingReview), "Awaiting review from you");
        assert_eq!(review_label(SearchReview::NoReview), "No reviews");
    }

    #[test]
    fn list_query_carries_the_repo_scope() {
        // data/model.ts:75-78.
        assert_eq!(
            list_search_query("openidea", "gitrune", &s(Some(SearchState::Open))),
            "type:pr repo:openidea/gitrune is:open"
        );
        assert_eq!(list_search_query("o", "r", &Search::default()), "type:pr repo:o/r");
    }

    #[test]
    fn history_text_lists_only_set_parts_in_order() {
        // list/model.ts:95-105, the format quoted by g15 row 32.
        let v = Search {
            query: Some("login".into()),
            state: Some(SearchState::Open),
            label: Some("x".into()),
            assignee: Some("y".into()),
            review_state: Some(SearchReview::AwaitingReview),
            author: Some("z".into()),
            sort: Some(SearchSort::Newest),
        };
        assert_eq!(
            search_history_text(&v),
            "\"login\" state:\"Open\" label:x assignee:y reviewState:\"Awaiting review\" author:z sort:\"Newest\""
        );
        assert_eq!(search_history_text(&Search::default()), "");
    }

    #[test]
    fn history_drops_filter_free_and_default_searches() {
        // data/searchHistory.ts:26-34 + list/model.ts:147.
        let h = vec![s(Some(SearchState::Open))];
        assert_eq!(with_search(&h, &Search::default()), h, "a filter-free search is not kept");
        assert_eq!(with_search(&h, &default_search()), h, "the default filter is never stored");
        let v = Search { state: Some(SearchState::Closed), ..Search::default() };
        let got = with_search(&h, &v);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], v, "newest first");
        // Re-adding the DEFAULT is ignored outright (searchHistory.ts:29: "never
        // defaultSearch"); re-adding a non-default moves it up instead of duplicating.
        let again = with_search(&got, &h[0]);
        assert_eq!(again, got, "the default filter never enters the history");
        // A NON-default entry re-added moves to the front (searchHistory.ts:33).
        let other = Search { label: Some("bug".into()), ..Search::default() };
        let with_other = with_search(&got, &other);
        assert_eq!(with_other[0], other);
        let moved = with_search(&with_other, &got[0]);
        assert_eq!(moved.len(), 3);
        assert_eq!(moved[0], got[0]);
        // MAX_HISTORY = 10.
        let mut big: Vec<Search> =
            (0..12).map(|i| Search { author: Some(format!("u{i}")), ..Search::default() }).collect();
        big = with_search(&big, &Search { author: Some("new".into()), ..Search::default() });
        assert_eq!(big.len(), MAX_HISTORY);
        assert_eq!(big[0].author.as_deref(), Some("new"));
    }

    #[test]
    fn quick_filters_are_the_four_intellij_ones() {
        // list/model.ts:33-40.
        let f = quick_filters("me");
        assert_eq!(f[0].1, "Open");
        assert_eq!(f[1].1, "Your pull requests");
        assert_eq!(f[2].1, "Assigned to you");
        assert_eq!(f[3].1, "Review requests");
        assert!(same_search(&f[0].2, &default_search()));
        assert_eq!(f[1].2.author.as_deref(), Some("me"));
        assert_eq!(f[2].2.assignee.as_deref(), Some("me"));
        assert_eq!(f[3].2.review_state, Some(SearchReview::AwaitingReview));
        // A quick filter is checked only when the search IS it exactly (list/model.ts:46).
        let partly = Search { state: Some(SearchState::Open), label: Some("bug".into()), ..Search::default() };
        assert!(!same_search(&partly, &f[0].2));
    }

    #[test]
    fn paging_threshold_is_seventy_percent() {
        // list/model.ts:206-209.
        assert!(past_threshold(0.0, 100.0, 0.0), "no content counts as past");
        assert!(!past_threshold(0.0, 100.0, 1000.0));
        assert!(past_threshold(600.0, 100.0, 1000.0), "70% reached");
        assert!(past_threshold(0.0, 700.0, 1000.0));
        assert!(!past_threshold(0.0, 699.0, 1000.0));
    }

    #[test]
    fn default_direction_finds_main_in_a_real_clone() {
        // E: base-head detection on a bare-origin clone (mirrors g12's seed).
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("bare");
        let seed = dir.path().join("seed");
        let clone = dir.path().join("clone");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&seed).unwrap();
        let g = |cwd: &std::path::Path, args: &[&str]| {
            let r = std::process::Command::new("git")
                .args(["-c", "core.autocrlf=false", "-C", &cwd.display().to_string()])
                .args(args)
                .output()
                .unwrap();
            assert!(r.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&r.stderr));
            String::from_utf8_lossy(&r.stdout).trim().to_string()
        };
        g(&base, &["init", "--bare", "-b", "main"]);
        g(&seed, &["init", "-b", "main"]);
        std::fs::write(seed.join("a.txt"), "x\n").unwrap();
        g(&seed, &["add", "-A"]);
        g(&seed, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-m", "seed"]);
        g(&seed, &["remote", "add", "origin", &base.display().to_string()]);
        g(&seed, &["push", "-u", "origin", "main"]);
        g(&seed, &["checkout", "-b", "feature-x"]);
        std::fs::write(seed.join("note.md"), "note\n").unwrap();
        g(&seed, &["add", "-A"]);
        g(&seed, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-m", "Add the evidence note"]);
        g(&seed, &["push", "origin", "feature-x"]);
        g(&seed, &["checkout", "main"]);
        std::fs::create_dir_all(clone.parent().unwrap()).unwrap();
        let r = std::process::Command::new("git")
            .args(["clone", &base.display().to_string(), &clone.display().to_string()])
            .output()
            .unwrap();
        assert!(r.status.success(), "clone: {}", String::from_utf8_lossy(&r.stderr));
        g(&clone, &["checkout", "-b", "feature-x", "origin/feature-x"]);
        g(&clone, &["checkout", "main"]);
        let mut e = Engine::new(dir.path().join("cfg"));
        e.open_project(&clone).unwrap();
        let branches: Vec<(String, bool, Option<String>, Option<String>)> = e
            .vcs_branches()
            .unwrap()
            .iter()
            .map(|b| (b.name.clone(), b.remote, b.upstream.clone(), (!b.commit.is_empty()).then(|| b.commit.clone())))
            .collect();
        let names: Vec<&str> = branches.iter().map(|b| b.0.as_str()).collect();
        assert!(names.contains(&"origin/main"), "remote refs visible: {names:?}");
        let d =
            default_direction(&branches, &["origin".to_string()], "origin", &Some("main".to_string()), Some("main"));
        assert_eq!(d.base_branch.as_deref(), Some("main"), "base found among origin/* refs: {names:?}");
        assert_eq!(d.head_branch.as_deref(), Some("main"));
        assert_eq!(d.tracked_base.as_deref(), Some("main"), "main tracks origin/main");
        let d2 = default_direction(&branches, &["origin".to_string()], "origin", &None, Some("feature-x"));
        assert_eq!(d2.base_branch.as_deref(), Some("main"), "master missing, main found");
        assert_eq!(d2.tracked_base.as_deref(), Some("feature-x"), "tracked base name = upstream branch");
        // commits of origin/main..feature-x through the range field.
        let q = log_query_for("origin/main..feature-x");
        let commits = e.vcs_log(&q).unwrap();
        assert_eq!(commits.len(), 1, "one commit over the base");
        assert_eq!(commits[0].summary, "Add the evidence note");
    }

    #[test]
    fn state_tag_text_matches_the_pill_rule() {
        // data/model.ts:269-273 — MERGED/CLOSED win, DRAFT only for an open PR, nothing otherwise.
        assert_eq!(state_tag_text(ide_github::PrState::Open, true), Some("DRAFT"));
        assert_eq!(state_tag_text(ide_github::PrState::Merged, true), Some("MERGED"));
        assert_eq!(state_tag_text(ide_github::PrState::Open, false), None);
        assert_eq!(state_tag_text(ide_github::PrState::Closed, false), Some("CLOSED"));
        assert_eq!(state_tag_text(ide_github::PrState::Merged, false), Some("MERGED"));
    }

    #[test]
    fn details_pill_puts_draft_over_the_state() {
        // details/model.ts:39-44 + DetailsPanel.tsx:144-150 (draft passes state OPEN).
        assert_eq!(details_state_tag(ide_github::PrState::Open, false), None);
        assert_eq!(details_state_tag(ide_github::PrState::Open, true), Some("DRAFT"));
        assert_eq!(details_state_tag(ide_github::PrState::Merged, true), Some("DRAFT"));
        assert_eq!(details_state_tag(ide_github::PrState::Closed, false), Some("CLOSED"));
        assert_eq!(review_request_state(ide_github::PrState::Merged, false), ReviewRequestState::Merged);
    }

    #[test]
    fn info_line_omits_a_missing_author() {
        // list/model.ts:179-182.
        assert_eq!(info_line(7, "yesterday", Some("ann")), "#7 · created yesterday, by ann");
        assert_eq!(info_line(7, "just now", None), "#7 · created just now");
        assert_eq!(info_line(12, "on Dec 3", Some("")), "#12 · created on Dec 3");
    }

    #[test]
    fn comment_tooltip_has_three_arms() {
        // list/model.ts:173-176.
        assert_eq!(unresolved_comments_tooltip(0), "No unresolved comments");
        assert_eq!(unresolved_comments_tooltip(1), "1 unresolved comment");
        assert_eq!(unresolved_comments_tooltip(4), "4 unresolved comments");
    }

    #[test]
    fn pretty_date_buckets_are_the_reference_ones() {
        // ui/prettyDate.ts:34-53. Hotfix 11: seam-injected at offset 0 = the UTC frame the
        // pre-hotfix fixtures pin (the absolute-day tail would otherwise read the runner's
        // own zone — lessons §4-16). The delta arms are offset-invariant by construction.
        let now = 1_767_225_600_000.0; // 2026-01-01T00:00:00Z
        assert_eq!(pretty_date_at(now - 30_000.0, now, 0), "just now");
        assert_eq!(pretty_date_at(now - 60_000.0, now, 0), "1 minute ago");
        assert_eq!(pretty_date_at(now - 180_000.0, now, 0), "3 minutes ago");
        assert_eq!(pretty_date_at(now - 3_600_000.0, now, 0), "1 hour ago");
        assert_eq!(pretty_date_at(now - 3.0 * 3_600_000.0, now, 0), "3 hours ago");
        assert_eq!(pretty_date_at(now - 86_400_000.0, now, 0), "yesterday");
        assert_eq!(pretty_date_at(now - 3.0 * 86_400_000.0, now, 0), "3 days ago");
        assert_eq!(pretty_date_at(now - 29.0 * 86_400_000.0, now, 0), "29 days ago");
        // >= 30 days: "on {Mon D}", with the year across a year boundary.
        assert_eq!(pretty_date_at(now - 40.0 * 86_400_000.0, now, 0), "on Nov 22, 2025");
        assert_eq!(pretty_date_at(now - 60.0 * 86_400_000.0, now, 0), "on Nov 2, 2025");
        // A future stamp clamps to "just now" (Math.max(0, now - ms)).
        assert_eq!(pretty_date_at(now + 10_000.0, now, 0), "just now");
    }

    #[test]
    fn pretty_date_within_the_same_year_drops_the_year() {
        let now = parse_iso_ms("2026-12-26T00:00:00Z").unwrap();
        let same = parse_iso_ms("2026-06-01T00:00:00Z").unwrap();
        assert_eq!(pretty_date_at(same, now, 0), "on Jun 1");
        let prev = parse_iso_ms("2025-12-01T00:00:00Z").unwrap();
        assert_eq!(pretty_date_at(prev, now, 0), "on Dec 1, 2025");
    }

    /// Hotfix 11: the ≥30-day absolute-calendar-day tail buckets on LOCAL days
    /// (prettyDate.ts:21-26 getFullYear/toLocaleDateString), while the elapsed-delta arms
    /// stay offset-invariant. The old UTC-frame fixtures pin offset 0 verbatim.
    #[test]
    fn h11_pretty_date_local_day_bucket_at_the_tail() {
        // 2025-11-22T16:00:00Z: UTC day 22, +08:00 local day 23.
        let date = parse_iso_ms("2025-11-22T16:00:00Z").unwrap();
        let now = parse_iso_ms("2026-01-01T00:00:00Z").unwrap();
        assert_eq!(pretty_date_at(date, now, 0), "on Nov 22, 2025", "UTC frame (pre-hotfix)");
        assert_eq!(pretty_date_at(date, now, 28_800), "on Nov 23, 2025", "local +08:00 day");
        // Year-boundary flip rides the same bucket: local +8 pushes 2025-12-31T20:00Z onto
        // New Year's Day, matching now's local year — the bare form drops the year.
        let late = parse_iso_ms("2025-12-31T20:00:00Z").unwrap();
        let dnow = parse_iso_ms("2026-12-26T00:00:00Z").unwrap();
        assert_eq!(pretty_date_at(late, dnow, 0), "on Dec 31, 2025");
        assert_eq!(pretty_date_at(late, dnow, 28_800), "on Jan 1", "local year == now's");
        // Delta arms unchanged by the offset (duration math, tz-invariant — left alone).
        assert_eq!(pretty_date_at(now - 3.0 * 86_400_000.0, now, 28_800), "3 days ago");
        assert_eq!(pretty_date_at(now - 86_400_000.0, now, -18_000), "yesterday");
        // Live wrapper == seam at the machine offset; row_date carries it to the ISO lane.
        let off = crate::log::local_offset_secs();
        assert_eq!(pretty_date(date, now), pretty_date_at(date, now, off));
        assert_eq!(row_date("2025-11-22T16:00:00Z", now), row_date_at("2025-11-22T16:00:00Z", now, off));
        assert_eq!(row_date_at("nope", now, off), "", "unparseable stays empty");
    }

    #[test]
    fn iso_parsing_handles_the_gh_shapes() {
        // gh emits UTC stamps; an offset must shift the epoch.
        let z = parse_iso_ms("2026-12-26T00:00:00Z").unwrap();
        let plus = parse_iso_ms("2026-12-26T02:00:00+02:00").unwrap();
        assert_eq!(z, plus, "02:00+02:00 == 00:00Z");
        assert_eq!(parse_iso_ms("2026-12-26T00:00:00.123Z"), Some(z));
        assert_eq!(parse_iso_ms("nope"), None);
        assert_eq!(parse_iso_ms(""), None);
        assert_eq!(parse_iso_ms("2026-13-01T00:00:00Z"), None, "month 13");
    }

    #[test]
    fn github_remote_urls_parse_like_the_reference() {
        // data/model.ts:417-423, the forms g15 row 11 needs.
        let cases = [
            "https://github.com/openidea/gitrune",
            "https://github.com/openidea/gitrune.git",
            "https://github.com/openidea/gitrune/",
            "git@github.com:openidea/gitrune.git",
            "ssh://git@github.com/openidea/gitrune.git",
            "ssh://git@github.com:22/openidea/gitrune.git",
            "git://github.com/openidea/gitrune",
        ];
        for url in cases {
            let got = parse_github_remote(url).unwrap_or_else(|| panic!("parse {url}"));
            assert_eq!(got.0, "openidea", "{url} owner");
            assert_eq!(got.1, "gitrune", "{url} name");
        }
        let www = parse_github_remote("http://www.github.com/a/b.git").unwrap();
        assert_eq!((www.0.as_str(), www.1.as_str()), ("a", "b"), "www.host parses too");
        // Not GitHub.
        for url in
            ["https://gitlab.com/a/b", "git@bitbucket.org:x/y.git", "https://github.com/onlyowner", "/local/path"]
        {
            assert_eq!(parse_github_remote(url), None, "{url}");
        }
    }

    #[test]
    fn remote_lookup_matches_ssh_aliases_by_path() {
        // data/model.ts:429-444: an alias host is still the repository's remote.
        let remotes = vec![
            GhRemote {
                owner: "me".into(),
                name: "App".into(),
                remote: "origin".into(),
                url: "git@work-github:me/app.git".into(),
            },
            GhRemote {
                owner: "org".into(),
                name: "app".into(),
                remote: "upstream".into(),
                url: "https://github.com/org/app/".into(),
            },
        ];
        assert_eq!(remote_of_repository(&remotes, "me", "app").map(|r| r.remote.as_str()), Some("origin"));
        assert_eq!(remote_of_repository(&remotes, "ORG", "APP").map(|r| r.remote.as_str()), Some("upstream"));
        assert_eq!(remote_of_repository(&remotes, "x", "app"), None);
    }

    #[test]
    fn display_name_shows_the_owner_only_when_owners_differ() {
        // data/model.ts:407-414 + the selector's always:true (PullRequestsToolWindow.tsx:116).
        let one = vec![GhRemote { owner: "a".into(), name: "r".into(), remote: "origin".into(), url: String::new() }];
        assert_eq!(repository_display_name(&one, &one[0], false), "r");
        assert_eq!(repository_display_name(&one, &one[0], true), "a/r");
        let two = vec![
            GhRemote { owner: "a".into(), name: "r".into(), remote: "origin".into(), url: String::new() },
            GhRemote { owner: "b".into(), name: "r".into(), remote: "up".into(), url: String::new() },
        ];
        assert_eq!(repository_display_name(&two, &two[0], false), "a/r");
        let same_owner = vec![
            GhRemote { owner: "a".into(), name: "r".into(), remote: "origin".into(), url: String::new() },
            GhRemote { owner: "a".into(), name: "s".into(), remote: "up".into(), url: String::new() },
        ];
        assert_eq!(repository_display_name(&same_owner, &same_owner[0], false), "r", "same owners: bare name");
    }

    #[test]
    fn github_remotes_deduplicate_per_repository() {
        // data/repository.ts:108-118.
        let r = github_remotes(&[
            ("origin".into(), "https://github.com/a/b.git".into()),
            ("mirror".into(), "git@github.com:a/b.git".into()),
            ("other".into(), "https://gitlab.com/a/b.git".into()),
            ("fork".into(), "https://github.com/c/b.git".into()),
        ]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].remote, "origin", "the first remote of a repository wins");
        assert_eq!(r[1].owner, "c");
    }

    #[test]
    fn with_query_empty_text_clears_it() {
        // list/model.ts:108-111.
        let v = Search { query: Some("x".into()), state: Some(SearchState::Open), ..Search::default() };
        assert_eq!(with_query(&v, "").query, None);
        assert_eq!(with_query(&v, "y").query.as_deref(), Some("y"));
        assert_eq!(with_query(&v, "").state, v.state, "the other fields survive");
    }

    // ------------------------------------------------------------------ W11

    #[test]
    fn availability_gate_follows_the_window_order() {
        // PullRequestsToolWindow.tsx:203-220.
        use ide_github::GhAvailability as A;
        assert_eq!(gate(None, false, false), Gate::Connecting);
        assert_eq!(gate(None, false, true), Gate::Connecting);
        assert_eq!(gate(Some(&A::NotInstalled), false, false), Gate::Unavailable(A::NotInstalled));
        let err = A::Error { message: "boom".into() };
        assert_eq!(gate(Some(&err), true, false), Gate::Unavailable(err.clone()), "not ready wins over connected");
        let ready = A::Ready {
            repo: ide_github::GhRepo {
                name_with_owner: "o/r".into(),
                url: "https://github.com/o/r".into(),
                default_branch: Some("main".into()),
                merge_commit_allowed: true,
                squash_merge_allowed: true,
                rebase_merge_allowed: true,
                viewer_permission: "WRITE".into(),
            },
            login: Some("me".into()),
        };
        assert_eq!(gate(Some(&ready), true, false), Gate::Tabs);
        assert_eq!(gate(Some(&ready), false, true), Gate::Connecting);
        assert_eq!(gate(Some(&ready), false, false), Gate::Selector);
    }

    #[test]
    fn unavailable_copy_is_verbatim() {
        // :37-94, the exact titles / bodies / button labels g15 rows 14-17 quote.
        use ide_github::GhAvailability as A;
        let (t, b, a) = unavailable_copy(&A::NotInstalled);
        assert_eq!(t, "GitHub CLI is not installed");
        assert_eq!(b[0], "Pull requests use the gh command line tool. Install it, then run gh auth login.");
        assert_eq!(a, vec!["Install gh\u{2026}", "Retry"]);
        let (t, b, a) = unavailable_copy(&A::NotLoggedIn { message: "please run gh auth login".into() });
        assert_eq!(t, "Not logged in to GitHub");
        assert_eq!(b[0], "Run gh auth login in a terminal, then retry.");
        assert_eq!(a, vec!["Run gh auth login", "Retry"]);
        let (t, b, a) = unavailable_copy(&A::NotGitHub { message: "no gh remotes".into() });
        assert_eq!(t, "No GitHub repository");
        assert_eq!(b[0], "This project has no remote on GitHub.");
        assert_eq!(b[1], "no gh remotes", "the raw gh line follows (g15 row 16)");
        assert_eq!(a, vec!["Retry"]);
        let (t, b, a) = unavailable_copy(&A::Error { message: "unexpected gh output: x".into() });
        assert_eq!(t, "Could not reach GitHub");
        assert_eq!(b[0], "unexpected gh output: x");
        assert_eq!(a, vec!["Retry"]);
    }

    #[test]
    fn gh_failure_classification_uses_the_crate() {
        // g15 row 18 = crates/ide-github/src/model.rs:578-598; the shell adopts it verbatim.
        assert!(matches!(
            ide_github::classify_failure("To get started with GitHub CLI, please run:  gh auth login"),
            ide_github::GhAvailability::NotLoggedIn { .. }
        ));
        assert!(matches!(
            ide_github::classify_failure(
                "none of the git remotes configured for this repository point to a known GitHub host."
            ),
            ide_github::GhAvailability::NotGitHub { .. }
        ));
        assert!(matches!(
            ide_github::classify_failure("HTTP 502: bad gateway"),
            ide_github::GhAvailability::Error { .. }
        ));
        // gh-missing message the crate emits when the executable is absent (lib.rs:47).
        // (Not triggered here: gh may exist on some machines; the shim tests cover the states.)
    }

    #[test]
    fn list_argv_matches_the_crate_builder() {
        // The shell passes the crate's own list_args through unchanged (g15 [ipc]).
        let q = list_query(&default_search(), 50);
        let args = crate::engine::list_args(&q);
        assert_eq!(&args[0..2], ["pr", "list"]);
        assert!(args.iter().any(|a| a == &ide_github::LIST_FIELDS.to_string()), "--json carries the LIST_FIELDS");
        assert!(args.windows(2).any(|w| w[0] == "--limit" && w[1] == "50"));
        assert!(args.windows(2).any(|w| w[0] == "--state" && w[1] == "open"));
        // Merged + author/label/review/sort terms land in --search.
        let v = Search {
            state: Some(SearchState::Merged),
            author: Some("ann".into()),
            label: Some("bug".into()),
            review_state: Some(SearchReview::Approved),
            sort: Some(SearchSort::Oldest),
            query: Some("login".into()),
            ..Search::default()
        };
        let q = list_query(&v, 100);
        let args = crate::engine::list_args(&q);
        let i = args.iter().position(|a| a == "--search").unwrap();
        assert_eq!(args[i + 1], "(login) review:approved author:ann label:\"bug\" sort:created-asc");
        assert!(args.windows(2).any(|w| w[0] == "--state" && w[1] == "merged"));
    }

    #[test]
    fn create_argv_and_validations_mirror_the_crate() {
        // ide-github lib.rs:229-245: title/base validated BEFORE anything runs (no repo needed while
        // push=false). The facade keeps the Tauri command's order: the project root resolves
        // first (src-tauri github.rs:127), so without a project it answers "no project open".
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::new(dir.path().to_path_buf());
        let blank = ide_github::CreatePullRequest {
            title: "  ".into(),
            body: String::new(),
            base: "main".into(),
            draft: false,
            push: false,
        };
        let cancel = ide_core::CancellationToken::new();
        let silent = |_: String| {};
        assert_eq!(e.gh_pr_create(&blank, &cancel, &silent).unwrap_err(), "no project open", "facade order");
        // The crate-level validation (the same function the Tauri command calls):
        assert_eq!(
            ide_github::create(dir.path(), &blank, &cancel, &silent).unwrap_err().message,
            "the title must not be empty"
        );
        let nobase = ide_github::CreatePullRequest { title: "t".into(), base: String::new(), ..blank.clone() };
        assert_eq!(
            ide_github::create(dir.path(), &nobase, &cancel, &silent).unwrap_err().message,
            "choose a base branch"
        );
        let flag = ide_github::CreatePullRequest { title: "t".into(), base: "-x".into(), ..blank.clone() };
        assert_eq!(
            ide_github::create(dir.path(), &flag, &cancel, &silent).unwrap_err().message,
            "choose a base branch"
        );
    }

    #[test]
    fn search_json_roundtrips_like_normalize_search() {
        // data/model.ts:95-112.
        let v = Search {
            query: Some("a b".into()),
            state: Some(SearchState::Closed),
            assignee: Some("me".into()),
            review_state: Some(SearchReview::AwaitingReview),
            author: Some("x".into()),
            label: Some("l".into()),
            sort: Some(SearchSort::MostCommented),
        };
        let j = search_to_value(&v);
        assert_eq!(j["state"], "CLOSED");
        assert_eq!(j["reviewState"], "AWAITING_REVIEW");
        assert_eq!(j["sort"], "MOST_COMMENTED");
        let back = search_from_value(&j).unwrap();
        assert_eq!(back, v);
        // Unknown / empty fields normalize away.
        let junk = serde_json::json!({"state": "ZZZ", "author": "", "sort": 7, "reviewState": "NO_REVIEW"});
        let n = search_from_value(&junk).unwrap();
        assert_eq!(n.state, None);
        assert_eq!(n.author, None);
        assert_eq!(n.sort, None);
        assert_eq!(n.review_state, Some(SearchReview::NoReview));
    }

    #[test]
    fn chip_values_and_patch_rules() {
        // SearchPanel.tsx:346-384 + :335-339.
        let mut v = default_search();
        assert_eq!(chip_value(&v, Chip::State).as_deref(), Some("Open"));
        assert_eq!(chip_value(&v, Chip::Author), None);
        set_field(&mut v, Chip::Review, "Reviewed by you");
        assert_eq!(v.review_state, Some(SearchReview::ReviewedByMe));
        assert_eq!(chip_value(&v, Chip::Review).as_deref(), Some("Reviewed"), "chip text, popup label in the menu");
        clear_field(&mut v, Chip::State);
        assert_eq!(v.state, None, "a patch removes the key rather than nulling it");
        set_field(&mut v, Chip::Sort, "Least recently updated");
        assert_eq!(v.sort, Some(SearchSort::LeastRecentlyUpdated));
    }

    #[test]
    fn checkout_dialog_number_rule() {
        // ui/dialogs.tsx:110-113: leading "#" stripped, integer > 0 or OK stays disabled.
        assert_eq!(checkout_number("12"), Some(12));
        assert_eq!(checkout_number(" #7 "), Some(7));
        assert_eq!(checkout_number("0"), None);
        assert_eq!(checkout_number(""), None);
        assert_eq!(checkout_number("abc"), None);
        assert_eq!(checkout_number("-3"), None);
    }

    #[test]
    fn default_direction_picks_base_and_head() {
        // create/model.ts:74-82 + :107-124 (g15 row 100).
        let branches: Vec<(String, bool, Option<String>, Option<String>)> = vec![
            ("main".into(), false, Some("origin/main".into()), Some("c1".into())),
            ("topic".into(), false, None, Some("c2".into())),
            ("origin/main".into(), true, None, Some("c1".into())),
            ("origin/dev".into(), true, None, Some("c0".into())),
            ("up/main".into(), true, None, Some("c9".into())),
        ];
        let remotes = vec!["origin".to_string(), "up".to_string()];
        let d = default_direction(&branches, &remotes, "origin", &Some("main".to_string()), Some("topic"));
        assert_eq!(d.base_branch.as_deref(), Some("main"));
        assert_eq!(d.head_branch.as_deref(), Some("topic"));
        assert_eq!(d.tracked_base, None, "untracked head: no base match");
        // An unpushed branch tracks nothing; a branch tracking origin/main does.
        let d2 = default_direction(&branches, &remotes, "origin", &None, Some("main"));
        assert_eq!(d2.base_branch.as_deref(), Some("main"), "master missing, main found");
        assert_eq!(d2.tracked_base.as_deref(), Some("main"));
        // defaultBranch wins when present among the remote branches.
        let d3 = default_direction(&branches, &remotes, "origin", &Some("dev".to_string()), Some("topic"));
        assert_eq!(d3.base_branch.as_deref(), Some("dev"));
        // A remote that lacks the default falls through the candidate list.
        let d4 = default_direction(&branches, &remotes, "up", &Some("main".to_string()), Some("topic"));
        assert_eq!(d4.base_branch.as_deref(), Some("main"));
        let d5 = default_direction(&branches, &remotes, "up", &Some("nope".to_string()), Some("topic"));
        assert_eq!(d5.base_branch.as_deref(), Some("main"), "an unknown default still falls through to master/main");
        // (up/main exists, so a missing default still finds master/main:)
        let d6 = default_direction(&branches, &remotes, "up", &None, Some("topic"));
        assert_eq!(d6.base_branch.as_deref(), Some("main"));
    }

    #[test]
    fn check_branches_three_arms() {
        // create/model.ts:198-211 (g15 row 11).
        let commits = vec![("abc1234".to_string(), "do it".to_string())];
        assert_eq!(
            check_branches(&commits, "main", "topic", Some("main")),
            Check::NoChanges { base: "main".into(), head: "topic".into() },
            "the head tracks the base"
        );
        assert_eq!(
            check_branches(&[], "main", "topic", None),
            Check::NoChanges { base: "main".into(), head: "topic".into() },
            "no commits over the base"
        );
        assert_eq!(check_branches(&commits, "main", "topic", None), Check::Ok);
    }

    #[test]
    fn create_enablement_matrix() {
        // create/store.ts:368-370.
        let mut c = CreateForm::blank();
        assert!(!can_create(&c), "no check yet");
        c.check = Some(Check::Ok);
        assert!(can_create(&c));
        c.check = Some(Check::NoChanges { base: "m".into(), head: "t".into() });
        assert!(!can_create(&c));
        c.creation = Some(Creation::Creating);
        assert!(!can_create(&c), "a run blocks the button");
        c.check = Some(Check::Ok);
        assert!(!can_create(&c), "still running");
        c.creation = Some(Creation::Error("boom".into()));
        assert!(can_create(&c), "a failed attempt re-enables");
    }

    #[test]
    fn needs_push_matrix() {
        // create/model.ts:160-175 (the push-before-create decision, store.ts:372-405).
        let branches: Vec<(String, bool, Option<String>, Option<String>)> = vec![
            ("synced".into(), false, Some("origin/synced".into()), Some("a".into())),
            ("behind".into(), false, Some("origin/behind".into()), Some("b".into())),
            ("untracked".into(), false, None, Some("c".into())),
            ("origin/synced".into(), true, None, Some("a".into())),
            ("origin/behind".into(), true, None, Some("old".into())),
            ("origin/newbranch".into(), true, None, Some("z".into())),
        ];
        let remotes = vec!["origin".to_string()];
        let mut c = CreateForm::blank();
        c.head = Some("synced".into());
        c.needs_push_state(&branches, &remotes);
        assert!(!c.needs_push, "same tip: nothing to push");
        c.head = Some("behind".into());
        c.needs_push_state(&branches, &remotes);
        assert!(c.needs_push, "different tip");
        c.head = Some("untracked".into());
        c.needs_push_state(&branches, &remotes);
        assert!(c.needs_push, "no upstream -> the remote-branch dialog path");
        c.head = Some("origin/newbranch".into());
        c.needs_push_state(&branches, &remotes);
        assert!(!c.needs_push, "a remote head is never pushed (createFromForm pushes local only)");
    }

    #[test]
    fn gh_pr_list_parses_the_crate_fixture_shape() {
        // The crate parses gh's camelCase JSON; the shell feeds it the same fixture the shim
        // serves, pinning the field set the cards render from (g15 rows 19-28).
        let fixture = r#"[{
            "number": 42,
            "title": "Add the rune shell",
            "author": {"login": "heoo0124"},
            "state": "OPEN",
            "isDraft": false,
            "headRefName": "rune-v5",
            "baseRefName": "main",
            "createdAt": "2026-12-25T10:00:00Z",
            "updatedAt": "2026-12-26T09:00:00Z",
            "labels": [{"name": "enhancement", "color": "a2eeef"}],
            "reviewDecision": "REVIEW_REQUIRED",
            "url": "https://github.com/o/r/pull/42",
            "additions": 10,
            "deletions": 2
        }]"#;
        let parsed = ide_github::parse_list(fixture).unwrap();
        assert_eq!(parsed.len(), 1);
        let pr = &parsed[0];
        assert_eq!((pr.number, pr.title.as_str(), pr.author.as_str()), (42, "Add the rune shell", "heoo0124"));
        assert_eq!(pr.state, ide_github::PrState::Open);
        assert!(!pr.is_draft);
        assert_eq!(pr.head_ref, "rune-v5");
        assert_eq!(pr.base_ref, "main");
        assert_eq!(pr.labels[0].name, "enhancement");
        assert_eq!(state_tag_text(pr.state, pr.is_draft), None, "open non-draft renders no pill");
        let created = parse_iso_ms(&pr.created_at).unwrap();
        assert_eq!(
            info_line(pr.number, &row_date(&pr.created_at, created + 3.0 * 86_400_000.0), Some(&pr.author)),
            "#42 · created 3 days ago, by heoo0124"
        );
        // A draft closed PR still shows its state tag in a row (MERGED/CLOSED win).
        assert_eq!(state_tag_text(ide_github::PrState::Merged, true), Some("MERGED"));
    }

    #[test]
    fn gh_pr_view_parses_details_for_the_pane() {
        // crates/ide-github/tests/fixtures/pr_view.json shape, trimmed to what the pane reads.
        let fixture = r#"{
            "number": 7,
            "title": "W11",
            "author": {"login": "me"},
            "state": "OPEN",
            "isDraft": true,
            "headRefName": "w11",
            "baseRefName": "main",
            "createdAt": "2026-12-20T00:00:00Z",
            "updatedAt": "2026-12-24T00:00:00Z",
            "labels": [],
            "reviewDecision": "",
            "url": "https://github.com/o/r/pull/7",
            "additions": 1,
            "deletions": 0,
            "body": "the body",
            "headRefOid": "h1",
            "baseRefOid": "b1",
            "mergeable": "MERGEABLE",
            "mergeStateStatus": "CLEAN",
            "isCrossRepository": false,
            "statusCheckRollup": [
                {"__typename": "CheckRun", "name": "ci", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://x"}
            ],
            "reviewRequests": [{"requestedReviewer": {"login": "ann"}}],
            "reviews": [{"author": {"login": "ann"}, "state": "APPROVED", "submittedAt": "2026-12-21T00:00:00Z", "body": "ok"}],
            "assignees": [{"login": "bob"}],
            "commits": [{"oid": "c1", "messageHeadline": "one", "messageBody": "", "committedDate": "2026-12-20T00:00:00Z", "authors": [{"login": "me"}]}],
            "files": [{"path": "a.txt", "additions": 1, "deletions": 0, "changeType": "ADDED"}],
            "comments": [{"author": {"login": "bob"}, "body": "hi", "createdAt": "2026-12-22T00:00:00Z", "url": "https://c"}]
        }"#;
        let d = ide_github::parse_view(fixture).unwrap();
        assert_eq!(d.summary.author, "me");
        assert_eq!(details_state_tag(d.summary.state, d.summary.is_draft), Some("DRAFT"));
        assert_eq!(d.body, "the body");
        assert_eq!(d.mergeable, "MERGEABLE");
        assert_eq!(d.checks.len(), 1);
        assert_eq!(d.checks[0].status, ide_github::CheckStatus::Failure, "failures sort first");
        assert_eq!(d.reviewers[0].login, "ann");
        assert_eq!(d.assignees, vec!["bob".to_string()]);
        assert_eq!(d.files[0].path, "a.txt");
        // Timeline = comments + non-empty reviews, sorted oldest first (model.rs:432).
        assert_eq!(d.timeline.len(), 2);
        assert_eq!(d.timeline[0].author, "ann", "the 12-21 review precedes the 12-22 comment");
        assert_eq!(d.timeline[0].review_state.as_deref(), Some("APPROVED"));
        assert_eq!(d.timeline[1].author, "bob");
        assert_eq!(d.timeline[1].review_state, None);
    }

    #[test]
    fn remote_branch_name_sanitizes_like_the_reference() {
        // RemoteBranchDialog prefills cleanUpBranchNameOnTyping (platform/gitRefName.ts) — the
        // shell already ports it in worktree.rs (W10); reused here (row 106).
        assert_eq!(crate::worktree::clean_up_branch_name("feature new"), "feature-new");
        assert_eq!(crate::worktree::clean_up_branch_name("a\\b"), "ab", "backslash is a path separator: dropped");
    }

    #[test]
    fn recorder_defers_chip_only_and_saves_last_immediately() {
        // list/model.ts:139-151: text changed -> remember at once; chip-only -> 10 s timer that
        // later changes re-arm (the stored value is the current one when the timer fires).
        let mut r = Recorder::default();
        let open = default_search();
        assert_eq!(r.on_change(&open), None, "the initial call only saves");
        let merged = Search { state: Some(SearchState::Merged), ..Search::default() };
        assert_eq!(r.on_change(&merged), None, "no text change: the chip-only arm waits");
        assert!(r.pending.is_some());
        assert_eq!(r.tick(9_000.0), None, "not due yet");
        assert_eq!(r.tick(1_100.0).unwrap(), merged, "due: the current value enters history");
        // A text change stores at once and clears any timer.
        let withq = Search { query: Some("foo".into()), state: Some(SearchState::Merged), ..Search::default() };
        assert_eq!(r.on_change(&withq).unwrap(), withq);
        assert!(r.pending.is_none());
        // Chip-only re-arms (clearTimeout first) and the LATER value wins when it fires.
        let two = Search { query: Some("foo".into()), label: Some("bug".into()), ..merged.clone() };
        assert_eq!(r.on_change(&two), None);
        let three = Search { query: Some("foo".into()), label: Some("x".into()), ..merged.clone() };
        assert_eq!(r.on_change(&three), None);
        assert_eq!(r.tick(10_100.0).unwrap(), three);
        // The filter-free value and the default never enter, and no timer survives them.
        assert_eq!(r.on_change(&Search::default()), None);
        assert!(r.pending.is_none());
        assert_eq!(r.on_change(&open), None);
        assert!(r.pending.is_none(), "sameSearch(default) is excluded");
    }

    #[test]
    fn history_text_of_the_reference_example() {
        // g15 row 32 quotes the exact shape.
        let v = Search {
            query: Some("foo".into()),
            state: Some(SearchState::Open),
            label: Some("x".into()),
            assignee: Some("y".into()),
            review_state: Some(SearchReview::AwaitingReview),
            author: Some("z".into()),
            sort: Some(SearchSort::Newest),
        };
        assert_eq!(
            search_history_text(&v),
            "\"foo\" state:\"Open\" label:x assignee:y reviewState:\"Awaiting review\" author:z sort:\"Newest\""
        );
    }

    #[test]
    fn persistence_roundtrips_search_history() {
        // D-25 file layout: {"projects": {root: {repository, lastSearch, history}}}.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("github.json");
        let mut projects = serde_json::Map::new();
        let v = Search { state: Some(SearchState::Merged), author: Some("x".into()), ..Search::default() };
        projects.insert(
            "E:/repo".into(),
            serde_json::json!({
                "repository": "o/r",
                "lastSearch": search_to_value(&v),
                "history": [search_to_value(&v), search_to_value(&default_search())],
            }),
        );
        std::fs::write(&file, serde_json::to_vec(&serde_json::json!({"projects": projects})).unwrap()).unwrap();
        let map = read_persist(&file);
        let entry = map.get("E:/repo").unwrap();
        assert_eq!(entry["repository"], "o/r");
        assert_eq!(search_from_value(&entry["lastSearch"]).unwrap(), v);
        let hist: Vec<Search> = entry["history"].as_array().unwrap().iter().filter_map(search_from_value).collect();
        assert_eq!(hist[0], v);
        assert!(same_search(&hist[1], &default_search()));
        // A missing file reads empty.
        assert!(read_persist(&dir.path().join("none.json")).is_empty());
    }
}
