//! W7 (G9) view: the Git Log tab. Three panes per `GitLog.tsx:316-347` — Branches
//! (18% / min 120px, vertical toolbar column GitLog.tsx:487-534 + filter field
//! 536-544 + ref tree), the commit list (54% / min 25%) with the 32px filter bar
//! (chips Branch/User/Date/Paths = V4 miss #3, text field with Regex/Match Case,
//! trailing tool buttons) and the PAINTED graph lanes (V4 miss #2, `log::
//! paint_row_shape`) with refs badges (V4 miss #9) and the relative-date column
//! (V4 miss #1); then Details (28% / min 15%): changed files (double-click → the W6
//! diff viewer for parent↔commit, title `f (parent8 ↔ short8)` per
//! diffInput.ts:162-182) over the message block (GitLog.tsx:2762-2812).
//!
//! Pure paint path (rune AGENTS): every engine read lives in `log_poll`'s threads in
//! app.rs. The reference's per-event modifier flags exist here: `Tx::mods()` inside
//! press handlers (api-index: "a click can tell Shift-click … and Cmd-click …"), so
//! selection honours Shift/Ctrl exactly like GitLog.tsx:1447-1454.

use std::collections::HashSet;

use rune::{El, Key, KeyEvent, Shape, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Placement, TextInput};

use crate::app::{self, App, UiOps};
use crate::diff;
use crate::icons;
use crate::log::{self, BranchNodeKind, RefKind};
use crate::notify;
use crate::theme;

/// GitLog.module.css:48-57: the filter bar is 32px tall.
pub const BAR_H: f32 = 32.0;
/// Pane fractions + minima (GitLog.tsx:326-344).
pub const BRANCH_FRAC: f32 = 18.0;
pub const COMMIT_FRAC: f32 = 54.0;
pub const DETAIL_FRAC: f32 = 28.0;

/// The lane palette, spec order (graph.ts:577-586 resolved through theme.rs tokens).
pub fn lane_palette() -> [rune::Color; 8] {
    let t = theme::tokens();
    [t.accent, t.vcs_added, t.vcs_modified, t.syn_annotation, t.syn_number, t.syn_string, t.syn_type, t.danger]
}

/// Body of the Log tab (`git_body`'s "log" arm).
pub fn log_body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let p = &s.log_panel;
    if !s.engine.is_git() {
        // GitLog.tsx:189-194 empty state, verbatim texts.
        return col()
            .key("log-empty-repo")
            .role("region")
            .label("Version control is not configured")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .gap(6.0)
            .child(
                text("Version control is not configured")
                    .key("log-empty-title")
                    .font(k.ty.ui_medium)
                    .color(t.fg_strong)
                    .label("Version control is not configured"),
            )
            .child(
                text("The project is not a Git repository.")
                    .key("log-empty-body")
                    .font(k.ty.ui)
                    .color(t.fg_muted)
                    .label("The project is not a Git repository."),
            );
    }
    let mut panes = row().key("log-split").role("region").label("Log").grow(1.0).min_h(0.0).w_full();
    if p.opts.show_branches {
        panes = panes.child(branches_pane(s, k)).child(gap(4.0));
    }
    // 54+28 share (panes fractions, GitLog.tsx:326-344) — the right column carries both
    // the list and the details pane.
    let mut right = row().key("log-list-details").grow(COMMIT_FRAC + DETAIL_FRAC).min_h(0.0).min_w(0.0);
    right = right.child(commits_pane(s, k));
    if p.opts.show_details {
        right = right.child(gap(4.0)).child(details_pane(s, k));
    }
    panes = panes.child(right);
    // Popups, dialogs and menus mount as overlays.
    log_overlays(s, k, layer);
    panes
}

fn gap(w: f32) -> El {
    row().key("log-gap").w(w).h_full().shrink()
}

// ---- A. Branches pane -------------------------------------------------------

fn branches_pane(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    // Vertical toolbar (GitLog.tsx:487-534, role=toolbar aria-label "Branches").
    let bar = col()
        .key("log-toolbar")
        .role("toolbar")
        .label("Branches")
        .w(28.0)
        .shrink()
        .h_full()
        .gap(2.0)
        .pl(2.0)
        .pr(2.0)
        .pt(4.0)
        .pb(4.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(tool_button("log-tool-hide-branches", "Hide Branches", &icons::ARROW_LEFT, "vcs.log.showBranches", k))
        .child(tool_button("log-tool-new-branch", "New Branch", &icons::PLUS, "vcs.newBranch", k))
        .child(tool_button("log-tool-update", "Update", &icons::GIT_PULL, "vcs.update", k))
        .child(tool_button("log-tool-push", "Push", &icons::GIT_PUSH, "vcs.push", k))
        .child(tool_button("log-tool-refresh", "Refresh", &icons::REFRESH, "vcs.log.refresh", k));
    let tree = col()
        .key("log-branches")
        .role("tree")
        .label("Branches")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .gap(1.0)
        .tab_index(0)
        .focusable(true)
        .scroll(rune::ScrollSpec::default())
        // Hotfix-19 #7 (STATE row #7): the ref branches pane is the focusable `<Tree>` family
        // (GitLog.tsx:545, Tree.tsx:638) — Tree.module.css:72-78 gates the inactive shade.
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.log_panel.branch_focus_within = within;
        })
        .child(
            TextInput::new(&s.log_panel.branch_field)
                .label("Filter branches and tags")
                .placeholder("Branch or tag")
                .plain()
                .width(None)
                .on_edit(|a: &mut App| &mut a.log_panel.branch_field)
                .build(k)
                .key("log-branch-filter")
                .h(24.0)
                .shrink()
                .w_full(),
        )
        .children(branch_rows(s, k));
    col()
        .key("log-branches-pane")
        .grow(BRANCH_FRAC)
        .min_w(120.0)
        .h_full()
        .shrink()
        .child(row().key("log-branches-row").grow(1.0).min_h(0.0).child(bar).child(tree))
}

fn tool_button(key: &str, label: &str, icon: &'static rune::Icon, action: &'static str, k: &Kit) -> El {
    let id: &'static str = action;
    IconButton::new(icon)
        .variant(IconButtonVariant::Ghost)
        .control_size(rune_kit::ControlSize::Small)
        .label(label.to_string())
        .help(label.to_string())
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            app::dispatch(a, id, tx);
        })
        .build(k)
        .key(key)
}

fn branch_rows(s: &App, k: &Kit) -> Vec<El> {
    let t = theme::tokens();
    let p = &s.log_panel;
    let nodes = log::branch_tree(&p.branches, &p.tags, p.head.as_deref(), &p.branch_field.text);
    let mut out: Vec<El> = Vec::new();
    let visible = nodes.iter().filter(|n| n.kind != BranchNodeKind::Group);
    if !p.branch_field.text.is_empty() && visible.clone().all(|n| n.kind == BranchNodeKind::Head) {
        out.push(
            text("No matching branches")
                .key("log-branch-empty")
                .font(k.ty.small)
                .color(t.fg_muted)
                .pl(8.0)
                .label("No matching branches"),
        );
    }
    for (i, n) in nodes.iter().enumerate() {
        let selected = p.branch_selected.iter().any(|k2| k2 == &n.key);
        let glyph_name = match n.kind {
            BranchNodeKind::Head => &icons::COMMIT,
            BranchNodeKind::Tag => &icons::KEYBOARD,
            BranchNodeKind::Branch if n.current => &icons::CURRENT_BRANCH,
            BranchNodeKind::Branch => &icons::BRANCH,
            BranchNodeKind::Remote => &icons::FOLDER,
            BranchNodeKind::Folder => &icons::FOLDER,
            BranchNodeKind::Group => &icons::CHEVRON_DOWN,
        };
        let mut el = row()
            .key(format!("log-branch-row-{i}"))
            .role(if n.kind == BranchNodeKind::Group { "button" } else { "treeitem" })
            .label(branch_a11y(n))
            .a11y_selected(selected)
            .h(24.0)
            .shrink()
            .w_full()
            .gap(4.0)
            .items_center()
            .pl(4.0 + n.depth as f32 * 12.0)
            .pr(4.0)
            .fill(if selected {
                // Hotfix-19 #7 (STATE row #7): Tree.module.css:72-78 — inactive while the
                // branches host is unfocused.
                if p.branch_focus_within { t.bg_tree_selected } else { t.bg_tree_selected_inactive }
            } else {
                rune::Color::TRANSPARENT
            })
            .hover(t.bg_toolbar_hover)
            .on_press({
                let key = n.key.clone();
                move |a: &mut App, tx: &mut rune::Tx| {
                    // Hotfix-19 #7: press focuses the TREE host (rows aren't focusable).
                    tx.focus("log-branches", false);
                    let m = tx.mods();
                    let p = &mut a.log_panel;
                    if p.branch_selected.iter().any(|k| *k == key) && !m.shift && !m.ctrl {
                        p.branch_selected.clear();
                    } else {
                        log::push_or_toggle(&mut p.branch_selected, &key);
                    }
                    p.branch_lead = Some(key.clone());
                    p.tab_rev += 1;
                }
            })
            .on_double_press({
                let path = n.path.clone();
                move |a: &mut App, _tx: &mut rune::Tx| {
                    // double-click / Enter = set the Branch filter (GitLog.tsx:576-582).
                    if let Some(path) = path.clone() {
                        a.log_panel.filters.branches = vec![path];
                        a.log_panel.rev += 1;
                    }
                }
            })
            .on_secondary_press({
                let key = n.key.clone();
                move |a: &mut App, ptr: rune::PointerPress, _tx: &mut rune::Tx| {
                    a.log_panel.branch_menu_row = Some(key.clone());
                    a.log_panel.menu_at = Some((ptr.x, ptr.y));
                    a.log_panel.branch_menu.open();
                }
            });
        el = el.child(crate::app::glyph(glyph_name, 16.0).color(t.fg_muted)).child(
            text(n.label.clone())
                .key(format!("log-branch-label-{i}"))
                .font(k.ty.ui)
                .color(if n.current { t.fg_strong } else { t.fg })
                .truncate()
                .grow(1.0)
                .min_w(0.0)
                .label(n.label.clone()),
        );
        // Trailing detail (GitLog.tsx:352-362): current + sync chips when non-zero.
        if n.current || n.ahead > 0 || n.behind > 0 {
            let mut detail = row().key(format!("log-branch-detail-{i}")).gap(3.0).items_center().shrink();
            if n.current {
                detail = detail.child(
                    text("current")
                        .key(format!("log-branch-current-{i}"))
                        .font(k.ty.small)
                        .color(t.fg_muted)
                        .label("current"),
                );
            }
            if n.behind > 0 {
                detail = detail.child(crate::app::glyph(&icons::ARROW_DOWN, 12.0).color(t.fg_muted)).child(
                    text(n.behind.to_string())
                        .key(format!("log-branch-behind-{i}"))
                        .font(k.ty.small)
                        .color(t.fg_muted)
                        .label("behind"),
                );
            }
            if n.ahead > 0 {
                detail = detail.child(crate::app::glyph(&icons::ARROW_UP, 12.0).color(t.fg_muted)).child(
                    text(n.ahead.to_string())
                        .key(format!("log-branch-ahead-{i}"))
                        .font(k.ty.small)
                        .color(t.fg_muted)
                        .label("ahead"),
                );
            }
            el = el.child(detail);
        }
        out.push(el);
    }
    out
}

fn branch_a11y(n: &log::BranchNode) -> String {
    match n.kind {
        BranchNodeKind::Head => "HEAD (Current Branch)".to_string(),
        BranchNodeKind::Group | BranchNodeKind::Folder => n.label.clone(),
        BranchNodeKind::Tag => format!("tag {}", n.label),
        BranchNodeKind::Remote => format!("remote {}", n.label),
        _ => {
            let mut s = n.label.clone();
            if n.current {
                s.push_str(" current");
            }
            if n.ahead > 0 {
                s.push_str(&format!(", {} ahead", n.ahead));
            }
            if n.behind > 0 {
                s.push_str(&format!(", {} behind", n.behind));
            }
            s
        }
    }
}

// ---- D. Filter bar ----------------------------------------------------------

fn filter_bar(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let p = &s.log_panel;
    let mut bar = row()
        .key("log-filters")
        .role("toolbar")
        .label("Log filters")
        .w_full()
        .h(BAR_H)
        .shrink()
        .clip_x()
        .items_center()
        .gap(4.0)
        .pl(6.0)
        .pr(8.0);
    if !p.opts.show_branches {
        bar = bar.child(tool_button(
            "log-tool-show-branches",
            "Show Branches",
            &icons::ARROW_RIGHT,
            "vcs.log.showBranches",
            k,
        ));
    }
    // Text field + embedded Regex / Match Case toggles (GitLog.tsx:918-940).
    let field = row()
        .key("log-text-filter-row")
        .w(260.0)
        .min_w(110.0)
        .shrink()
        .h(24.0)
        .shrink()
        .items_center()
        .radius(4.0)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
        .fill(t.bg_input)
        .child(
            TextInput::new(&p.text_field)
                .label("Filter by message")
                .placeholder("Text or hash")
                .plain()
                .width(None)
                .on_edit(|a: &mut App| &mut a.log_panel.text_field)
                .build(k)
                .key("log-text-filter")
                .grow(1.0)
                .min_w(0.0),
        )
        .child(filter_toggle(k, "log-toggle-regex", "Regex", &icons::MINUS, p.filters.regex, "vcs.log.filter.regex"))
        .child(filter_toggle(
            k,
            "log-toggle-case",
            "Match Case",
            &icons::EDIT,
            p.filters.match_case,
            "vcs.log.filter.matchCase",
        ));
    bar = bar.child(field);
    bar = bar
        .child(chip(s, k, "branch", "Branch", branch_value(p), "log-chip-branch"))
        .child(chip(s, k, "user", "User", p.filters.authors.join(", "), "log-chip-user"))
        .child(chip(
            s,
            k,
            "date",
            "Date",
            p.filters.date.as_ref().map(|d| d.label.clone()).unwrap_or_default(),
            "log-chip-date",
        ))
        .child(chip(s, k, "paths", "Paths", paths_value(p), "log-chip-paths"));
    bar = bar.child(col().key("log-filters-grow").grow(1.0).min_w(0.0).h(1.0).shrink());
    bar = bar
        .child(tool_button("log-btn-bookmarks", "Bookmarked Commits", &icons::CHANGELIST, "vcs.log.bookmarks", k))
        .child(tool_button("log-btn-new-tab", "Open Another Log Tab", &icons::PLUS, "vcs.log.newTab", k))
        .child(tool_button("log-btn-recent", "Recent Filters", &icons::HISTORY, "vcs.log.recentFilters", k))
        .child(tool_button("log-btn-refresh", "Refresh", &icons::REFRESH, "vcs.log.refresh", k))
        .child(tool_button("log-btn-graph-options", "Graph Options", &icons::ARROW_DOWN, "vcs.log.graphOptions", k))
        .child(tool_button("log-btn-view-options", "View Options", &icons::SHOW, "vcs.log.viewOptions", k))
        .child(tool_button("log-btn-goto", "Go to Hash/Branch/Tag", &icons::LOCATE, "vcs.log.goToRef", k));
    bar
}

fn filter_toggle(k: &Kit, key: &str, label: &str, icon: &'static rune::Icon, on: bool, action: &'static str) -> El {
    let id: &'static str = action;
    IconButton::new(icon)
        .variant(IconButtonVariant::Ghost)
        .control_size(rune_kit::ControlSize::Small)
        .label(label.to_string())
        .help(label.to_string())
        .pressed(on)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            app::dispatch(a, id, tx);
        })
        .build(k)
        .key(key)
}

/// One filter chip (FilterButton, GitLog.tsx:671-698): `{Label}: {value}` + clear.
fn chip(_s: &App, k: &Kit, which: &'static str, label: &str, value: String, key: &str) -> El {
    let t = theme::tokens();
    let set = !value.is_empty();
    let a11y = if set { format!("{label}: {value}") } else { label.to_string() };
    let w = which;
    let mut el = row()
        .key(key)
        .role("button")
        .label(a11y.clone())
        .h(24.0)
        .shrink()
        .min_w(56.0)
        .shrink()
        .items_center()
        .gap(2.0)
        .radius(4.0)
        .pl(6.0)
        .pr(2.0)
        .cursor(rune::Cursor::Pointer)
        .fill(if set { t.bg_toolbar_selected } else { rune::Color::TRANSPARENT })
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            let p = &mut a.log_panel;
            match w {
                "branch" => p.branch_popup.open(),
                "user" => p.user_menu.open(),
                "date" => p.date_menu.open(),
                _ => p.paths_menu.open(),
            }
        });
    if set {
        el = el
            .child(
                text(format!("{label}:"))
                    .key(format!("{key}-label"))
                    .font(k.ty.ui)
                    .color(t.fg)
                    .truncate()
                    .max_w(220.0)
                    .label(a11y.clone()),
            )
            .child(
                text(value.clone())
                    .key(format!("{key}-value"))
                    .font(k.ty.ui_medium)
                    .color(t.fg_strong)
                    .truncate()
                    .max_w(220.0)
                    .label(value),
            )
            .child(
                IconButton::new(&icons::CLOSE)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(rune_kit::ControlSize::Small)
                    .label(format!("Clear {label} filter"))
                    .help(format!("Clear {label} filter"))
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        let p = &mut a.log_panel;
                        match w {
                            "branch" => p.filters.branches.clear(),
                            "user" => p.filters.authors.clear(),
                            "date" => p.filters.date = None,
                            _ => {
                                p.filters.paths.clear();
                                p.filters.path = None;
                            }
                        }
                        p.rev += 1;
                    })
                    .build(k)
                    .key(format!("{key}-clear")),
            );
    } else {
        el = el
            .child(
                text(label.to_string()).key(format!("{key}-label")).font(k.ty.ui).color(t.fg).label(label.to_string()),
            )
            .child(crate::app::glyph(&icons::CHEVRON_DOWN, 12.0).color(t.fg_muted));
    }
    el
}

fn branch_value(p: &log::Panel) -> String {
    if let Some(r) = &p.filters.range { r.clone() } else { p.filters.branches.join(", ") }
}

fn paths_value(p: &log::Panel) -> String {
    if !p.filters.paths.is_empty() {
        p.filters.paths.join(", ")
    } else if let Some(path) = &p.filters.path {
        path.clone()
    } else {
        String::new()
    }
}

// ---- C. Commit list + graph --------------------------------------------------

fn commits_pane(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let p = &s.log_panel;
    let palette = lane_palette();
    let head_id = p.head_commit.clone();
    let remote_names: HashSet<String> = p.branches.iter().filter(|b| b.remote).map(|b| b.name.clone()).collect();
    let active_key = format!("log-row-{}", p.cursor);
    let mut list = col()
        .key("log-list")
        .role("listbox")
        .label("Commits")
        .multiselectable(true)
        .active_descendant(active_key)
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .tab_index(0)
        .focusable(true)
        .scroll(rune::ScrollSpec::default())
        .on_key(move |a: &mut App, ev: &KeyEvent, _tx| log_key(a, ev))
        // Hotfix-16 #6 (STATE row #6): mirror `.list:focus-within` (GitLog.module.css:247-248) —
        // selection rides the ACTIVE blue only while focus is on/inside the list.
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.log_panel.list_focus_within = within;
        });
    if p.commits.is_empty() {
        let msg = if p.loading {
            "Loading…"
        } else if p.head_commit.is_some() || !p.commits.is_empty() {
            "No commits match the filters"
        } else {
            "No commits yet"
        };
        list = list
            .child(text(msg).key("log-empty").font(k.ty.ui).color(t.fg_muted).pt(12.0).pl(8.0).label(msg.to_string()));
    }
    for (i, c) in p.commits.iter().enumerate() {
        let g = p.graph.get(i);
        let is_head = head_id.as_deref() == Some(c.id.as_str());
        let selected = p.selected.iter().any(|x| x == &c.id);
        let on_branch = c.on_current_branch.unwrap_or(true);
        let mine = log::is_mine(&c.author, &c.email, p.me.as_deref());
        let bookmarked = p.bookmarks.contains_key(&log::Panel::bookmark_key(&c.id));
        let time = if p.opts.commit_timestamp && c.commit_time_ms > 0.0 { c.commit_time_ms } else { c.time_ms };
        let date_text = log::format_timestamp(time, p.now_ms);
        let mut row_el = row()
            .key(format!("log-row-{i}"))
            .role("option")
            .label(row_a11y(c, &date_text))
            .a11y_selected(selected)
            .h(log::ROW)
            .shrink()
            .w_full()
            .items_center()
            .gap(8.0)
            // Hotfix-14 AUDIT #4: GitLog.module.css:185 `.row { padding: 0 8px }` — the 8px pad
            // is the row's LEFT inset; the graph <svg> is a row child, so the padding-box contains
            // it: the whole row content (graph included) shifts +8. LANE math stays valid — lane
            // centres are CELL-relative (GitLog.tsx:2198 x=7+14·lane; paint = row.x+8+cell.x+7).
            .pl(8.0)
            .pr(8.0)
            .fill(if selected {
                // Hotfix-16 #6 (STATE row #6): GitLog.module.css:242-248 — a selected row is
                // --bg-tree-selected-inactive; the ACTIVE blue appears only under `.list:focus-within`
                // (tracked in p.list_focus_within). Pre-fix the lanes were swapped (always active).
                if p.list_focus_within {
                    t.bg_tree_selected
                } else {
                    t.bg_tree_selected_inactive
                }
            // The HEAD row gets NO background (`.headSubject` is bold-only, :294-296) — pre-fix
            // it painted inactive blue, visual noise the reference never shows. The is_head branch
            // is gone; is_head still feeds the graph painter below.
            } else if p.opts.highlight_current_branch && on_branch && !log::has_filters(&p.filters) {
                t.bg_log_current_branch
            } else {
                rune::Color::TRANSPARENT
            })
            // Hotfix-16 #13 (STATE row #13): `.row:hover` = --bg-tree-hover (GitLog.module.css:
            // 239-240), not the 9% toolbar overlay.
            .hover(t.bg_tree_hover)
            .on_press({
                let id = c.id.clone();
                // #6 focus model: a pointer press gives the LIST focus (rows are not `focusable`,
                // so `Tx::focus` would never bind on a row key — it takes the first focusable
                // element with that key or its focusable child, tx/focus.rs:46-54), so the
                // selection flips to the active lane like a real click does (`.list:focus-within`).
                move |a: &mut App, tx: &mut rune::Tx| {
                    tx.focus("log-list", false);
                    let m = tx.mods();
                    let ids: Vec<String> = a.log_panel.commits.iter().map(|x| x.id.clone()).collect();
                    let p = &mut a.log_panel;
                    log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &id, m.shift, m.ctrl || m.alt);
                    p.cursor = log::index_of(&ids, &id).unwrap_or(0);
                    p.tab_rev += 1;
                    app::log_select(a, &id);
                }
            })
            .on_secondary_press({
                let id = c.id.clone();
                move |a: &mut App, ptr: rune::PointerPress, _tx: &mut rune::Tx| {
                    {
                        // right-click selects the row when it is not part of the
                        // selection already (GitLog.tsx:1447-1454).
                        let ids: Vec<String> = a.log_panel.commits.iter().map(|x| x.id.clone()).collect();
                        let p = &mut a.log_panel;
                        if !p.selected.iter().any(|x| x == &id) {
                            log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &id, false, false);
                            app::log_select(a, &id);
                        }
                    }
                    a.log_panel.menu_at = Some((ptr.x, ptr.y));
                    a.log_panel.commit_menu.open();
                }
            });
        // Graph cell: painted lanes (V4 miss #2 proof in the geometry dump).
        let graph = match g {
            Some(g) => {
                let sh: Shape = log::paint_row_shape(g, is_head, None, &palette);
                row()
                    .key(format!("log-graph-{i}"))
                    .role("img")
                    .label("Commit graph")
                    .w((g.width.max(1) as f32) * log::LANE + 4.0)
                    .shrink()
                    .h(log::ROW)
                    .shape(sh)
            }
            None => {
                row().key(format!("log-graph-{i}")).role("img").label("Commit graph").w(log::LANE).shrink().h(log::ROW)
            }
        };
        row_el = row_el.child(graph);
        if bookmarked {
            row_el = row_el
                .child(crate::app::glyph(&icons::CHANGELIST, 12.0).key(format!("log-bookmark-{i}")).color(t.fg_muted));
        }
        let badges = log::ref_labels(&c.refs, p.opts.compact_refs, p.opts.tag_names, &remote_names);
        if p.opts.refs_on_left {
            row_el = row_el.child(refs_el(&badges, i, k));
        }
        row_el = row_el.child(
            text(c.summary.clone())
                .key(format!("log-subject-{i}"))
                .font(k.ty.ui)
                .color(if p.opts.highlight_merges && c.parents.len() > 1 { t.fg_strong } else { t.fg })
                .truncate()
                .grow(1.0)
                .min_w(0.0)
                .help(c.summary.clone())
                .label(c.summary.clone()),
        );
        if !p.opts.refs_on_left {
            row_el = row_el.child(refs_el(&badges, i, k));
        }
        if p.opts.show_author {
            row_el = row_el.child(
                text(c.author.clone())
                    .key(format!("log-col-author-{i}"))
                    .font(if mine && p.opts.highlight_mine { k.ty.ui_medium } else { k.ty.ui })
                    .color(if mine && p.opts.highlight_mine { t.fg } else { t.fg_subtle })
                    .w(130.0)
                    .shrink()
                    .truncate()
                    .help(format!("{} <{}>", c.author, c.email))
                    .label(c.author.clone()),
            );
        }
        if p.opts.show_date {
            row_el = row_el.child(
                text(date_text.clone())
                    .key(format!("log-col-date-{i}"))
                    .font(k.ty.ui)
                    .color(t.fg_subtle)
                    .w(120.0)
                    .shrink()
                    .truncate()
                    .label(date_text),
            );
        }
        if p.opts.show_hash {
            row_el = row_el.child(
                text(c.short_id.clone())
                    .key(format!("log-col-hash-{i}"))
                    .font(k.ty.mono)
                    .color(t.fg_subtle)
                    .w(72.0)
                    .shrink()
                    .truncate()
                    .label(c.short_id.clone()),
            );
        }
        list = list.child(row_el);
    }
    if p.loading {
        list = list.child(
            row()
                .key("log-loading-row")
                .gap(6.0)
                .items_center()
                .pl(8.0)
                .h(log::ROW)
                .shrink()
                .child(text("Loading…").key("log-loading").font(k.ty.small).color(t.fg_subtle).label("Loading…")),
        );
    }
    if p.commits.iter().any(|c| c.log_position.unwrap_or(0) > 0) {
        list = list.child(
            Button::new("Load Newer Commits")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    a.log_panel.load_newer = true;
                    a.log_panel.rev += 1;
                })
                .build(k)
                .key("log-load-newer"),
        );
    }
    if let Some(e) = &p.error {
        list = list.child(
            text(e.clone()).key("log-error").role("alert").font(k.ty.small).color(t.danger).pl(8.0).label(e.clone()),
        );
    }
    col().key("log-commits-pane").grow(COMMIT_FRAC).min_w(25.0).h_full().shrink().child(filter_bar(s, k)).child(list)
}

fn refs_el(badges: &[log::RefLabel], i: usize, k: &Kit) -> El {
    let t = theme::tokens();
    let mut out = row().key(format!("log-refs-{i}")).gap(8.0).items_center().shrink().max_w(220.0);
    for (j, b) in badges.iter().enumerate() {
        let color = match b.kind {
            RefKind::Head => t.fg_strong,
            RefKind::Local => t.accent,
            RefKind::Remote => t.vcs_modified,
            RefKind::Tag => t.warning,
        };
        // The 11×11 tag-glyph slot + label (GitLog.module.css .ref::before mask; the
        // shell paints the masked glyph as a filled chip — NOTE shape, colours exact).
        out = out.child(
            row()
                .key(format!("log-ref-{i}-{j}"))
                .role("img")
                .label(format!("{} {}", kind_name(b.kind), b.title))
                .gap(3.0)
                .items_center()
                .shrink()
                .child(row().key(format!("log-ref-{i}-{j}-glyph")).w(11.0).h(11.0).shrink().radius(2.0).fill(color))
                .child(if b.text.is_empty() {
                    row().key(format!("log-ref-{i}-{j}-noname")).w(0.0).h(0.0).shrink()
                } else {
                    text(b.text.clone()).font(k.ty.small).color(t.fg).truncate().label(b.text.clone())
                }),
        );
    }
    out
}

fn kind_name(k: RefKind) -> &'static str {
    match k {
        RefKind::Head => "HEAD",
        RefKind::Local => "branch",
        RefKind::Remote => "remote",
        RefKind::Tag => "tag",
    }
}

fn row_a11y(c: &ide_vcs::Commit, date: &str) -> String {
    format!("{} {} {} {} {}", c.short_id, c.summary, c.author, date, c.refs.join(" "))
}

// ---- G. Keyboard on the list --------------------------------------------------

fn log_key(s: &mut App, ev: &KeyEvent) -> bool {
    let p = &mut s.log_panel;
    let ids: Vec<String> = p.commits.iter().map(|c| c.id.clone()).collect();
    let m = ev.mods;
    let (delta, page) = match &ev.key {
        Key::Down => (1, false),
        Key::Up => (-1, false),
        Key::PageDown => (1, true),
        Key::PageUp => (-1, true),
        Key::Home => {
            p.cursor = 0;
            log::key_move(&ids, &mut p.cursor, &mut p.selected, &mut p.anchor, &mut p.lead, 0, m.shift, false);
            return true;
        }
        Key::End => {
            p.cursor = ids.len().saturating_sub(1);
            log::key_move(&ids, &mut p.cursor, &mut p.selected, &mut p.anchor, &mut p.lead, 0, m.shift, false);
            return true;
        }
        Key::Left => {
            // Go to Child Commit (GitLog.tsx:1538-1547).
            let cur = p.lead.clone().or_else(|| ids.get(p.cursor).cloned());
            if let Some(cur) = cur {
                if let Some(child) = log::find_child(&p.commits, &cur) {
                    p.cursor = log::index_of(&ids, &child).unwrap_or(0);
                    log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &child, false, false);
                }
            }
            return true;
        }
        Key::Right => {
            let cur = p.lead.clone().or_else(|| ids.get(p.cursor).cloned());
            if let Some(cur) = cur {
                if let Some(par) = log::find_parent(&p.commits, &cur) {
                    p.cursor = log::index_of(&ids, &par).unwrap_or(0);
                    log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &par, false, false);
                }
            }
            return true;
        }
        Key::Enter => {
            let cur = p.lead.clone().or_else(|| ids.get(p.cursor).cloned());
            if let Some(cur) = cur {
                log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &cur, false, false);
            }
            return true;
        }
        _ => return false,
    };
    log::key_move(&ids, &mut p.cursor, &mut p.selected, &mut p.anchor, &mut p.lead, delta, m.shift, page);
    true
}

// ---- E. Details pane ----------------------------------------------------------

fn details_pane(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let p = &s.log_panel;
    let Some(id) = p.lead.clone() else {
        return col()
            .key("log-details")
            .role("region")
            .label("Details")
            .grow(DETAIL_FRAC)
            .min_w(15.0)
            .h_full()
            .shrink()
            .items_center()
            .justify_center()
            .child(
                text("Select a commit to view changes")
                    .key("log-details-empty")
                    .font(k.ty.ui)
                    .color(t.fg_muted)
                    .label("Select a commit to view changes"),
            );
    };
    let Some(commit) = p.commits.iter().find(|c| c.id == id).cloned() else {
        return col().key("log-details").grow(DETAIL_FRAC).min_w(15.0).h_full().shrink();
    };
    let files: Vec<ide_vcs::ChangedFile> =
        p.files.as_ref().filter(|(fid, _)| *fid == id).map(|(_, f)| f.clone()).unwrap_or_default();
    let rows = log::file_rows(&files, &p.file_stats, p.opts.group_by_directory);
    let mut files_col = col()
        .key("log-files")
        .role("tree")
        .label("Changed files")
        .grow(0.6)
        .min_h(60.0)
        .w_full()
        .shrink()
        .tab_index(0)
        .focusable(true)
        .scroll(rune::ScrollSpec::default())
        // Hotfix-19 #7 (STATE row #7): the ref files pane is the focusable `<Tree>` family
        // (GitLog.tsx:2681, Tree.tsx:638) — selection rides Tree.module.css:72-78 lanes.
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.log_panel.file_focus_within = within;
        });
    let count_label = format!(
        "{}{}",
        log::file_count(files.len()),
        if p.selected.len() > 1 { format!(" in {} commits", p.selected.len()) } else { String::new() }
    );
    let mut head = row()
        .key("log-files-toolbar")
        .role("toolbar")
        .label("Changed files")
        .w_full()
        .h(BAR_H)
        .shrink()
        .items_center()
        .gap(4.0)
        .pl(4.0)
        .child(
            IconButton::new(&icons::DIFF)
                .variant(IconButtonVariant::Ghost)
                .control_size(rune_kit::ControlSize::Small)
                .label("Show Diff")
                .help("Show Diff")
                .on_press(|a: &mut App, tx: &mut rune::Tx| {
                    let id = a.log_panel.lead.clone();
                    let f = a.log_panel.file_sel.clone();
                    open_file_diff(a, tx, id.as_deref(), f.as_deref(), false);
                })
                .build(k)
                .key("log-files-show-diff"),
        )
        .child(
            IconButton::new(&icons::REVERT)
                .variant(IconButtonVariant::Ghost)
                .control_size(rune_kit::ControlSize::Small)
                .label("Revert Selected Changes")
                .help("Revert Selected Changes")
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    app::show_status_info(a, "Revert Selected Changes: engine wiring lands with W17 (NOTE)")
                })
                .build(k)
                .key("log-files-revert"),
        )
        .child(
            text(if files.is_empty() || p.loading { String::new() } else { count_label.clone() })
                .key("log-files-count")
                .font(k.ty.small)
                .color(t.fg_muted)
                .label(count_label.clone()),
        );
    if !files.is_empty() && !p.file_stats.is_empty() {
        let added: u32 = p.file_stats.iter().map(|s2| s2.added).sum();
        let removed: u32 = p.file_stats.iter().map(|s2| s2.removed).sum();
        head = head.child(
            row()
                .key("log-files-stats")
                .gap(6.0)
                .grow(1.0)
                .min_w(0.0)
                .justify_end()
                .shrink()
                .child(
                    text(format!("+{added}"))
                        .key("log-files-added")
                        .font(k.ty.mono)
                        .color(t.vcs_added)
                        .label(format!("{added} lines added")),
                )
                .child(
                    text(format!("\u{2212}{removed}"))
                        .key("log-files-removed")
                        .font(k.ty.mono)
                        .color(t.vcs_deleted)
                        .label(format!("{removed} lines deleted")),
                ),
        );
    }
    files_col = files_col.child(head);
    for (i, r) in rows.iter().enumerate() {
        let selected = p.file_sel.as_deref() == Some(r.key.as_str());
        let color = if r.dir {
            t.fg
        } else {
            match r.kind {
                Some(ide_vcs::ChangeKind::Added) | Some(ide_vcs::ChangeKind::Untracked) => t.vcs_added,
                Some(ide_vcs::ChangeKind::Modified) | Some(ide_vcs::ChangeKind::Renamed) => t.vcs_modified,
                Some(ide_vcs::ChangeKind::Deleted) => t.vcs_deleted,
                Some(ide_vcs::ChangeKind::Ignored) => t.vcs_ignored,
                Some(ide_vcs::ChangeKind::Conflicted) => t.vcs_conflict,
                _ => t.fg,
            }
        };
        let mut el = row()
            .key(format!("log-file-{i}"))
            .role(if r.dir { "treeitem" } else { "option" })
            .label(file_a11y(r))
            .a11y_selected(selected)
            .h(24.0)
            .shrink()
            .w_full()
            .gap(4.0)
            .items_center()
            .pl(4.0 + r.depth as f32 * 12.0)
            .pr(4.0)
            .fill(if selected {
                // Hotfix-19 #7 (STATE row #7): Tree.module.css:72-78 — inactive while the
                // files host is unfocused.
                if p.file_focus_within { t.bg_tree_selected } else { t.bg_tree_selected_inactive }
            } else {
                rune::Color::TRANSPARENT
            })
            .hover(t.bg_toolbar_hover)
            .on_press({
                let key = r.key.clone();
                let dir = r.dir;
                move |a: &mut App, tx: &mut rune::Tx| {
                    if !dir {
                        // Hotfix-19 #7: press focuses the host (rows aren't focusable).
                        tx.focus("log-files", false);
                        a.log_panel.file_sel = Some(key.clone());
                        a.log_panel.tab_rev += 1;
                    }
                }
            })
            .on_double_press({
                let key = r.key.clone();
                move |a: &mut App, tx: &mut rune::Tx| {
                    // double-click / Enter opens the W6 diff viewer (GitLog.tsx:2696).
                    let id = a.log_panel.lead.clone();
                    open_file_diff(a, tx, id.as_deref(), Some(&key), true);
                }
            })
            .on_secondary_press({
                let key = r.key.clone();
                move |a: &mut App, ptr: rune::PointerPress, _tx: &mut rune::Tx| {
                    a.log_panel.file_sel = Some(key.clone());
                    a.log_panel.menu_at = Some((ptr.x, ptr.y));
                    a.log_panel.file_menu.open();
                }
            })
            .child(crate::app::glyph(if r.dir { &icons::FOLDER } else { &icons::EDIT }, 16.0).color(t.fg_muted))
            .child(
                text(r.label.clone())
                    .key(format!("log-file-{i}-label"))
                    .font(k.ty.ui)
                    .color(color)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0)
                    .help(if r.dir { r.key.clone() } else { rename_tip(r) })
                    .label(r.label.clone()),
            );
        if let Some(old) = &r.old_path {
            el = el.child(
                text(format!("renamed from {}", old.rsplit('/').next().unwrap_or(old)))
                    .font(k.ty.small)
                    .color(t.fg_muted)
                    .label("renamed"),
            );
        }
        if !r.dir && (r.added > 0 || r.removed > 0) {
            el = el.child(
                row()
                    .key(format!("log-file-{i}-stats"))
                    .gap(4.0)
                    .shrink()
                    .child(
                        text(format!("+{}", r.added))
                            .font(k.ty.small)
                            .color(t.vcs_added)
                            .label(format!("{} lines added", r.added)),
                    )
                    .child(
                        text(format!("\u{2212}{}", r.removed))
                            .font(k.ty.small)
                            .color(t.vcs_deleted)
                            .label(format!("{} lines deleted", r.removed)),
                    ),
            );
        }
        files_col = files_col.child(el);
    }
    if files.is_empty() && !p.loading {
        files_col = files_col.child(
            text("Select a file to preview its changes")
                .key("log-files-hint")
                .font(k.ty.small)
                .color(t.fg_muted)
                .pl(8.0)
                .label("Select a file to preview its changes"),
        );
    }
    // Message block (GitLog.tsx:2762-2812).
    let details = p.details.as_ref().filter(|(did, _)| *did == id).map(|(_, d)| d.clone());
    let message = details.as_ref().map(|d| d.message.clone()).unwrap_or_else(|| commit.message.clone());
    let mut lines = message.trim_end().split('\n');
    let subject = lines.next().unwrap_or("").to_string();
    let body = lines.collect::<Vec<_>>().join("\n").trim_start_matches('\n').to_string();
    let short8: String = commit.id.chars().take(8).collect();
    let mut msg = col()
        .key("log-message")
        .role("region")
        .label("Commit message")
        .grow(0.4)
        .min_h(60.0)
        .w_full()
        .shrink()
        .gap(6.0)
        .pl(12.0)
        .pr(12.0)
        .pt(10.0)
        .pb(10.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .scroll(rune::ScrollSpec::default());
    msg = msg.child(
        text(subject.clone())
            .key("log-msg-subject")
            .font(rune::TextStyle { weight: 700.0, ..k.ty.ui })
            .color(t.fg_strong)
            .label(subject.clone()),
    );
    if !body.is_empty() {
        msg = msg.child(text(body.clone()).key("log-msg-body").font(k.ty.ui).color(t.fg).label(body));
    }
    let id_full = commit.id.clone();
    let meta = row()
        .key("log-msg-meta1")
        .gap(4.0)
        .items_center()
        .shrink()
        .child(
            Button::new(commit.short_id.clone())
                .variant(ButtonVariant::Ghost)
                .help("Copy revision number")
                .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                    tx.copy_text(&id_full);
                    // clipboard-only in the reference (historyActions.tsx:283): hint channel.
                    app::show_status_info(a, "Copied the revision number");
                })
                .build(k)
                .key("log-msg-hash"),
        )
        .child(
            text(format!("{} <{}>", commit.author, commit.email))
                .font(k.ty.ui)
                .color(t.fg)
                .label(format!("{} {}", commit.author, commit.email)),
        )
        .child(text(format!("on {}", local_string(commit.time_ms))).font(k.ty.ui).color(t.fg).label("on"));
    msg = msg.child(meta);
    if log::shows_committer(&commit) {
        let s2 = format!(
            "Committed by {} <{}> {}",
            commit.committer,
            commit.committer_email,
            local_string(commit.commit_time_ms)
        );
        msg = msg.child(text(s2.clone()).key("log-msg-committer").font(k.ty.ui).color(t.fg_muted).label(s2));
    }
    if !commit.parents.is_empty() {
        let label = if commit.parents.len() > 1 { "Merge of" } else { "Parent" };
        let mut pr = row()
            .key("log-msg-parents")
            .gap(4.0)
            .items_center()
            .shrink()
            .child(text(format!("{label}:")).font(k.ty.ui).color(t.fg_muted).label(label));
        for (j, par) in commit.parents.iter().enumerate() {
            let short: String = par.chars().take(8).collect();
            let full = par.clone();
            if j > 0 {
                pr = pr.child(text(",").font(k.ty.ui).color(t.fg_muted).label(","));
            }
            pr = pr.child(
                Button::new(short.clone())
                    .variant(ButtonVariant::Ghost)
                    .help(short.clone())
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        // goToRef: reveal in the loaded page, else seek past it
                        // (logStore.ts:1206-1252; the chooser dialog for ambiguity is
                        // NOTE, the shell reveals the first match).
                        app::log_go_to_ref(a, &full);
                    })
                    .build(k)
                    .key(format!("log-parent-{j}")),
            );
        }
        msg = msg.child(pr);
    }
    if let Some(d) = &details {
        let bl = if d.containing_branches.is_empty() {
            "Containing branches: None".to_string()
        } else {
            format!("Containing branches: {}", d.containing_branches.join(", "))
        };
        msg = msg.child(text(bl.clone()).key("log-msg-branches").font(k.ty.ui).color(t.fg_muted).label(bl));
        let sig = format!(
            "Signature: {}{}",
            log::signature_label(&d.signature),
            if d.signer.is_empty() { String::new() } else { format!(" · {}", d.signer) }
        );
        msg = msg.child(
            text(sig.clone())
                .key("log-msg-signature")
                .font(k.ty.ui)
                .color(t.fg_muted)
                .help(
                    [d.signer.clone(), d.key.clone(), d.fingerprint.clone()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
                .label(sig),
        );
    }
    let mut out = col()
        .key("log-details")
        .role("region")
        .label("Details")
        .grow(DETAIL_FRAC)
        .min_w(15.0)
        .h_full()
        .shrink()
        .child(files_col)
        .child(col().key("log-details-split").h(4.0).w_full().shrink())
        .child(msg);
    if !commit.refs.is_empty() {
        let remote: HashSet<String> = p.branches.iter().filter(|b| b.remote).map(|b| b.name.clone()).collect();
        let badges = log::ref_labels(&commit.refs, false, true, &remote);
        out = out.child(refs_el(&badges, 900, k));
    }
    let _ = short8;
    out
}

fn rename_tip(r: &log::FileRow) -> String {
    match &r.old_path {
        Some(old) => format!("{old} → {}", r.key),
        None => r.key.clone(),
    }
}

fn file_a11y(r: &log::FileRow) -> String {
    if r.dir { format!("{} folder", r.label) } else { format!("{} {}", kind_word(r.kind), r.key) }
}

fn kind_word(k: Option<ide_vcs::ChangeKind>) -> &'static str {
    match k {
        Some(ide_vcs::ChangeKind::Added) => "added",
        Some(ide_vcs::ChangeKind::Modified) => "modified",
        Some(ide_vcs::ChangeKind::Deleted) => "deleted",
        Some(ide_vcs::ChangeKind::Renamed) => "renamed",
        Some(ide_vcs::ChangeKind::Untracked) => "untracked",
        Some(ide_vcs::ChangeKind::Ignored) => "ignored",
        Some(ide_vcs::ChangeKind::Conflicted) => "conflict",
        None => "changed",
    }
}

/// `new Date(ms).toLocaleString()` stand-in — NOTE fixed "YYYY-MM-DD HH:mm" shape
/// (rune has no Intl locale formatter; the parts the spec lists all appear).
/// Hotfix 11 (last same-family leftover): the reference reads LOCAL fields, so the live
/// wrapper resolves the single offset lane `log::local_offset_secs()` like the log columns
/// do — the old body was a UTC frame despite the name (day index + truncating hour math).
fn local_string(ms: f64) -> String {
    local_string_at(ms, log::local_offset_secs())
}

/// Offset-injected core (pure; the injection seam for tests — offset 0 = the old UTC frame
/// the original literals pin). Day half reuses the shared `log::local_day_at` and the clock
/// half `log::clock_at`, so no offset math is duplicated here.
fn local_string_at(ms: f64, offset_secs: i64) -> String {
    let (y, m, d) = civil_from_days(log::local_day_at(ms, offset_secs));
    format!("{y:04}-{m:02}-{d:02} {}", log::clock_at(ms, offset_secs))
}

/// Howard Hinnant's days→civil, on the day index `log::local_day_at` produced.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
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

/// Show Diff / double-click on a changed file: opens the W6 diff viewer for
/// `commitFileDiffData` (diffInput.ts:162-182): added/root → empty left
/// "(does not exist)"; deleted → empty right "(deleted)"; renames diff
/// `oldPath@parent` and the title keeps `f (parent8 ↔ short8)`.
pub fn open_file_diff(
    s: &mut App,
    tx: &mut dyn UiOps,
    commit_id: Option<&str>,
    file_key: Option<&str>,
    activate: bool,
) {
    let _ = tx;
    let (Some(id), Some(key)) = (commit_id, file_key) else {
        // actions.tsx:344 verbatim (group vcs, info).
        app::push_notification(s, notify::Request::vcs(notify::Level::Info, "Select a changed file to show its diff"));
        return;
    };
    let Some(commit) = s.log_panel.commits.iter().find(|c| c.id == id).cloned() else { return };
    let Some(f) = s.log_panel.files.as_ref().and_then(|(_, fs)| fs.iter().find(|f| f.path == key).cloned()) else {
        // Shell-only timing arm: transient hint (deviation D-6).
        app::show_status_info(s, "The file list has not loaded yet");
        return;
    };
    let root = s.root_path.clone();
    let path = format!("{root}/{}", f.path);
    let parent = commit.parents.first().cloned();
    let left = match (&parent, f.kind) {
        (None, _) | (_, ide_vcs::ChangeKind::Added) | (_, ide_vcs::ChangeKind::Untracked) => {
            diff::DiffSide::Text { text: String::new(), label: "(does not exist)".into() }
        }
        (Some(p), _) => diff::DiffSide::Rev {
            rev: p.clone(),
            path: f.old_path.as_ref().map(|o| format!("{root}/{o}")),
            label: Some(p.chars().take(8).collect()),
        },
    };
    let right = if f.kind == ide_vcs::ChangeKind::Deleted {
        diff::DiffSide::Text { text: String::new(), label: "(deleted)".into() }
    } else {
        diff::DiffSide::Rev { rev: commit.id.clone(), path: None, label: Some(commit.short_id.clone()) }
    };
    let chain: Vec<String> = s
        .log_panel
        .files
        .as_ref()
        .map(|(_, fs)| fs.iter().map(|x| format!("{root}/{}", x.path).replace('\\', "/")).collect())
        .unwrap_or_default();
    let data = diff::DiffData {
        path: path.replace('\\', "/"),
        left,
        right,
        line: None,
        line_side: None,
        title: None,
        reveal: None,
        embedded: false,
        mode: None,
        chain,
    };
    let key = app::open_diff(s, data, false, activate, true);
    s.pending_focus = Some((format!("diff-tab-{key}"), 6));
}

// ---- popups, menus, dialogs ----------------------------------------------------

/// Renders the panel's open menus/dialogs into `layer` (call AFTER the body).
pub fn log_overlays(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let p = &s.log_panel;
    if p.commit_menu.is_open() {
        let (x, y) = p.menu_at.unwrap_or((400.0, 200.0));
        let entries = commit_menu_entries(s);
        crate::menu::arm_menu(s, "log-commit-menu", 
            Menu::new("log-commit-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Commits")
                .open_state(&p.commit_menu, |a: &mut App| &mut a.log_panel.commit_menu)
                .at(x, y)
                .placement(Placement::BottomStart)
                .min_width(300.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.branch_menu.is_open() {
        let (x, y) = p.menu_at.unwrap_or((200.0, 200.0));
        let row_key = p.branch_menu_row.clone().unwrap_or_default();
        let entries = branch_menu_entries(s, &row_key);
        crate::menu::arm_menu(s, "log-branch-menu", 
            Menu::new("log-branch-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Branch actions")
                .open_state(&p.branch_menu, |a: &mut App| &mut a.log_panel.branch_menu)
                .at(x, y)
                .placement(Placement::BottomStart)
                .min_width(280.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.file_menu.is_open() {
        let (x, y) = p.menu_at.unwrap_or((600.0, 300.0));
        let entries = file_menu_entries(s);
        crate::menu::arm_menu(s, "log-file-menu", 
            Menu::new("log-file-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Changed file")
                .open_state(&p.file_menu, |a: &mut App| &mut a.log_panel.file_menu)
                .at(x, y)
                .placement(Placement::BottomStart)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.graph_menu.is_open() {
        let entries = graph_menu_entries(s);
        crate::menu::arm_menu(s, "log-graph-menu", 
            Menu::new("log-graph-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Graph Options")
                .open_state(&p.graph_menu, |a: &mut App| &mut a.log_panel.graph_menu)
                .at(700.0, 90.0)
                .placement(Placement::BottomStart)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.view_menu.is_open() {
        let entries = view_menu_entries(s);
        crate::menu::arm_menu(s, "log-view-menu", 
            Menu::new("log-view-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("View Options")
                .open_state(&p.view_menu, |a: &mut App| &mut a.log_panel.view_menu)
                .at(740.0, 90.0)
                .placement(Placement::BottomStart)
                .min_width(280.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.bookmark_menu.is_open() {
        let entries = bookmark_menu_entries(s);
        crate::menu::arm_menu(s, "log-bookmark-menu", 
            Menu::new("log-bookmark-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Bookmarked Commits")
                .open_state(&p.bookmark_menu, |a: &mut App| &mut a.log_panel.bookmark_menu)
                .at(700.0, 120.0)
                .placement(Placement::BottomStart)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.user_menu.is_open() {
        let entries = user_menu_entries(s);
        crate::menu::arm_menu(s, "log-user-menu", 
            Menu::new("log-user-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Filter by User")
                .open_state(&p.user_menu, |a: &mut App| &mut a.log_panel.user_menu)
                .at(320.0, 90.0)
                .placement(Placement::BottomStart)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.date_menu.is_open() {
        let entries = date_menu_entries(s);
        crate::menu::arm_menu(s, "log-date-menu", 
            Menu::new("log-date-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Filter by Date")
                .open_state(&p.date_menu, |a: &mut App| &mut a.log_panel.date_menu)
                .at(400.0, 90.0)
                .placement(Placement::BottomStart)
                .min_width(220.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.paths_menu.is_open() {
        let entries = paths_menu_entries(s);
        crate::menu::arm_menu(s, "log-paths-menu", 
            Menu::new("log-paths-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Filter by Paths")
                .open_state(&p.paths_menu, |a: &mut App| &mut a.log_panel.paths_menu)
                .at(470.0, 90.0)
                .placement(Placement::BottomStart)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.recent_menu.is_open() {
        let entries = recent_menu_entries(s);
        crate::menu::arm_menu(s, "log-recent-menu", 
            Menu::new("log-recent-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Recent Filters")
                .open_state(&p.recent_menu, |a: &mut App| &mut a.log_panel.recent_menu)
                .at(640.0, 120.0)
                .placement(Placement::BottomStart)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    if p.goto_open {
        goto_card(s, k, layer);
    }
    if p.tag_open {
        tag_card(s, k, layer);
    }
    if p.rename_branch.is_some() {
        rename_card(s, k, layer);
    }
    if p.paths_open {
        paths_card(s, k, layer);
    }
    if p.branch_popup.is_open() {
        branch_popup(s, k, layer);
    }
}

// ---- G: action ids + dispatch -------------------------------------------------

/// The action ids this tab owns (registered in actions.rs, routed in dispatch).
pub const LOG_ACTIONS: [&str; 24] = [
    "vcs.log.refresh",
    "vcs.log.showBranches",
    "vcs.log.goToRef",
    "vcs.log.copyRevision",
    "vcs.log.copyMessage",
    "vcs.log.bookmarks",
    "vcs.log.newTab",
    "vcs.log.recentFilters",
    "vcs.log.graphOptions",
    "vcs.log.viewOptions",
    "vcs.log.cherryPick",
    "vcs.log.revert",
    "vcs.log.resetBranch",
    "vcs.log.goToParent",
    "vcs.log.goToChild",
    "vcs.log.compareVersions",
    "vcs.log.browseAtRevision",
    "vcs.log.newBranch",
    "vcs.log.tag",
    "vcs.log.pushToHere",
    "vcs.log.external",
    "vcs.log.filter.regex",
    "vcs.log.filter.matchCase",
    "vcs.log.createPatch",
];

pub fn is_log_action(id: &str) -> bool {
    LOG_ACTIONS.contains(&id)
        || id.starts_with("vcs.log.edit")
        || id.starts_with("vcs.log.fixup")
        || id.starts_with("vcs.log.squash")
        || id.starts_with("vcs.log.drop")
        || id.starts_with("vcs.log.interactive")
}

/// Routes a log action id (the reference's executeAction arms for vcs.log.*); true when
/// consumed. History rewriting (edit/fixup/squash/drop/interactive) stays a declared
/// stub toast (coverage: W17's interactive-rebase flow).
pub fn log_dispatch(s: &mut App, id: &str, tx: &mut dyn UiOps) -> bool {
    let p = &mut s.log_panel;
    match id {
        "vcs.log.refresh" => {
            p.recents.push(p.filters.clone());
            if p.recents.len() > 10 {
                p.recents.remove(0);
            }
            p.rev += 1;
            true
        }
        "vcs.log.showBranches" => {
            p.opts.show_branches = !p.opts.show_branches;
            let dir = s.engine.config_dir().to_path_buf();
            log::save_options(&dir, &p.opts);
            true
        }
        "vcs.log.goToRef" => {
            p.goto_open = true;
            p.goto_error = None;
            s.pending_focus = Some(("log-goto-input".to_string(), 6));
            true
        }
        "vcs.log.copyRevision" => {
            let ids: Vec<String> =
                if p.selected.is_empty() { p.lead.clone().into_iter().collect() } else { p.selected.clone() };
            let shorts: Vec<String> = ids
                .iter()
                .filter_map(|cid| p.commits.iter().find(|c| &c.id == cid))
                .map(|c| c.short_id.clone())
                .collect();
            if shorts.is_empty() {
                return true;
            }
            tx.copy_text(&shorts.join("\n"));
            let hint = if shorts.len() > 1 {
                format!("Copied {n} revision numbers", n = shorts.len())
            } else {
                "Copied the revision number".to_string()
            };
            app::show_status_info(s, &hint);
            true
        }
        "vcs.log.copyMessage" => {
            let Some(idc) = p.lead.clone() else { return true };
            let text = p
                .details
                .as_ref()
                .filter(|(did, _)| *did == idc)
                .map(|(_, d)| d.message.clone())
                .or_else(|| p.commits.iter().find(|c| c.id == idc).map(|c| c.message.clone()));
            if let Some(t) = text {
                tx.copy_text(&t);
                app::show_status_info(s, "Copied the commit message");
            }
            true
        }
        "vcs.log.bookmarks" => {
            p.bookmark_menu.open();
            true
        }
        "vcs.log.newTab" => {
            app::show_status_info(s, "Extra log tabs (In Tool Window / In Editor / External) land with W17 (NOTE)");
            true
        }
        "vcs.log.recentFilters" => {
            p.recent_menu.open();
            true
        }
        "vcs.log.graphOptions" => {
            p.graph_menu.open();
            true
        }
        "vcs.log.viewOptions" => {
            p.view_menu.open();
            true
        }
        "vcs.log.goToParent" => {
            let cur = p.lead.clone().or_else(|| p.commits.get(p.cursor).map(|c| c.id.clone()));
            if let Some(cur) = cur {
                if let Some(par) = log::find_parent(&p.commits, &cur) {
                    let ids: Vec<String> = p.commits.iter().map(|x| x.id.clone()).collect();
                    p.cursor = log::index_of(&ids, &par).unwrap_or(0);
                    log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &par, false, false);
                } else {
                    // The reference's neighbour walk is silent when the commit is not loaded; the
                    // shell keeps a transient hint so the keypress answers (NOTE D-6).
                    app::show_status_info(
                        s,
                        &format!("Commit is outside the loaded history · {}", cur.chars().take(8).collect::<String>()),
                    );
                }
            }
            true
        }
        "vcs.log.goToChild" => {
            let cur = p.lead.clone().or_else(|| p.commits.get(p.cursor).map(|c| c.id.clone()));
            if let Some(cur) = cur {
                if let Some(child) = log::find_child(&p.commits, &cur) {
                    let ids: Vec<String> = p.commits.iter().map(|x| x.id.clone()).collect();
                    p.cursor = log::index_of(&ids, &child).unwrap_or(0);
                    log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &child, false, false);
                }
            }
            true
        }
        "vcs.log.cherryPick" => {
            let ids: Vec<String> = p.selected.iter().rev().cloned().collect();
            if ids.is_empty() {
                return true;
            }
            // operations.tsx:271-299: progress "Cherry-picking", success `Cherry-picked
            // {label}`; the failure title "Cherry-pick failed" comes from the runner.
            let label =
                if ids.len() == 1 { commit_label_for(&s.log_panel, &ids[0]) } else { notify::commits_text(ids.len()) };
            app::spawn_git_notice(s, "Cherry-picking", move |e, on| match e.vcs_cherry_pick(&ids, on) {
                Ok(()) => Ok(notify::JobNotice::info_key(format!("Cherry-picked {label}"), notify::KEY_OPERATION)),
                Err(_err) if conflicted(e) => Ok(notify::JobNotice::None),
                Err(err) => Err(err),
            });
            s.log_panel.rev += 1;
            true
        }
        "vcs.log.revert" => {
            let ids: Vec<String> = p.selected.clone();
            if ids.is_empty() {
                return true;
            }
            let label =
                if ids.len() == 1 { commit_label_for(&s.log_panel, &ids[0]) } else { notify::commits_text(ids.len()) };
            app::spawn_git_notice(s, "Reverting", move |e, on| match e.vcs_revert(&ids, on) {
                Ok(()) => Ok(notify::JobNotice::info_key(format!("Reverted {label}"), notify::KEY_OPERATION)),
                Err(_err) if conflicted(e) => Ok(notify::JobNotice::None),
                Err(err) => Err(err),
            });
            s.log_panel.rev += 1;
            true
        }
        "vcs.log.resetBranch" => {
            let Some(id) = p.lead.clone() else { return true };
            // operations.tsx:342-348: `Reset {head} to {short} ({mode})`.
            let head = {
                let h = s.engine.branch_label();
                if h.is_empty() { "HEAD".to_string() } else { h }
            };
            let short = id.chars().take(8).collect::<String>();
            app::spawn_git_notice(s, "Resetting", move |e, on| {
                e.vcs_reset(&id, ide_vcs::ResetMode::Mixed, on)?;
                Ok(notify::JobNotice::info_key(notify::reset_success(&head, &short, "mixed"), notify::KEY_OPERATION))
            });
            s.log_panel.rev += 1;
            true
        }
        "vcs.log.compareVersions" => {
            let sel: Vec<String> = p.selected.clone();
            if sel.len() == 2 {
                let data = diff::DiffData {
                    path: format!(
                        "compare:{}…{}",
                        sel[1].chars().take(8).collect::<String>(),
                        sel[0].chars().take(8).collect::<String>()
                    ),
                    left: diff::DiffSide::Rev {
                        rev: sel[1].clone(),
                        path: None,
                        label: Some(sel[1].chars().take(8).collect()),
                    },
                    right: diff::DiffSide::Rev {
                        rev: sel[0].clone(),
                        path: None,
                        label: Some(sel[0].chars().take(8).collect()),
                    },
                    line: None,
                    line_side: None,
                    title: Some(format!(
                        "Compare Versions ({} ↔ {})",
                        sel[1].chars().take(8).collect::<String>(),
                        sel[0].chars().take(8).collect::<String>()
                    )),
                    reveal: None,
                    embedded: false,
                    mode: None,
                    chain: Vec::new(),
                };
                app::open_diff(s, data, false, true, true);
            } else {
                // historyActions.tsx:323 verbatim (group vcs, info).
                app::push_notification(s, notify::Request::vcs(notify::Level::Info, "Select two commits to compare"));
            }
            true
        }
        "vcs.log.browseAtRevision" => {
            app::show_status_info(s, "Browse Repository at Revision (RevisionBrowser.tsx) lands with W17 (NOTE)");
            true
        }
        "vcs.log.newBranch" => {
            p.new_branch_start = p.lead.clone();
            s.new_branch = Some(rune::TextEdit::default());
            true
        }
        "vcs.log.tag" => {
            let Some(id) = p.lead.clone() else { return true };
            p.tag_commit = Some(id);
            p.tag_edit = rune::TextEdit::default();
            p.tag_open = true;
            s.pending_focus = Some(("log-tag-input".to_string(), 6));
            true
        }
        "vcs.log.pushToHere" => {
            // W8: a push is a REMOTE op (progress balloon +
            // "Push successful"/"Push failed" under vcs.remote).
            app::remote_push(s);
            true
        }
        "vcs.log.external" => {
            app::show_status_info(s, "Open in External Tool (vcs_open_external_log) lands with W17 (NOTE)");
            true
        }
        "vcs.log.createPatch" => {
            app::show_status_info(s, "Create Patch… arrives with the W13 shelf/patch slice (NOTE)");
            true
        }
        "vcs.log.filter.regex" => {
            p.filters.regex = !p.filters.regex;
            p.rev += 1;
            true
        }
        "vcs.log.filter.matchCase" => {
            p.filters.match_case = !p.filters.match_case;
            p.rev += 1;
            true
        }
        "vcs.log.editMessage"
        | "vcs.log.fixup"
        | "vcs.log.squashInto"
        | "vcs.log.drop"
        | "vcs.log.interactiveRebase" => {
            app::show_status_info(s, &format!("{id}: history rewriting from the Log lands with W17 (NOTE)"));
            true
        }
        _ => false,
    }
}

fn mi(key: &str, label: impl Into<String>, f: impl Fn(&mut App, &mut rune::Tx) + 'static) -> rune_kit::MenuEntry {
    rune_kit::MenuEntry::item(MenuItem::new(label).key(key.to_string()).on_select_tx(f))
}

/// The Paths filter dialog (PathFilterDialog.tsx:15-137, width 560): a checkbox list of
/// the repository paths seen in the loaded log + the checked list + OK/Cancel. The
/// reference lazily browses the repo tree; the shell seeds candidates from the loaded
/// page's changed files + the recent sets (declared NOTE).
fn paths_card(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let p = &s.log_panel;
    // W7 fix (08): candidates = the REAL repo-root listing (fs_read_dir; dirs carry a "/"
    // suffix so a picked node is a valid pathspec) UNION the session/page-seen set. The
    // old hardcoded ["src","docs","Cargo.toml"] list was fiction — picking "src" in a repo
    // without a src/ directory yielded 0 rows (`git log -- :(literal)src` = empty), which
    // is what 08.narrowed caught. Paths stay repo-relative with `/` separators (the
    // engine's rel_path passes them through; lessons §4.2/§4.3).
    let mut listed: Vec<String> = Vec::new();
    if let Ok(entries) = s.engine.fs_read_dir(std::path::Path::new(&s.root_path)) {
        for e in entries {
            let name = e.name.clone();
            listed.push(if matches!(e.kind, ide_vfs::EntryKind::Dir) { format!("{name}/") } else { name });
        }
    }
    let candidates = log::merge_path_candidates(&listed, &p.path_options);
    let checked = p.filters.paths.clone();
    let list = col()
        .key("log-paths-list")
        .role("dialog")
        .label("Filter by Paths")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.paths_open = false)
        .child(
            col()
                .key("log-paths-dialog")
                .role("group")
                .label("Filter by Paths")
                .w(560.0)
                .shrink()
                .gap(8.0)
                .pl(16.0)
                .pr(16.0)
                .pt(16.0)
                .pb(16.0)
                // Hotfix-14 AUDIT #10: centered titled dialog card → --radius-dialog 10
                // (Dialog.module.css:29-31 window variant; tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text("Filter by Paths")
                        .key("log-paths-title")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("Filter by Paths"),
                )
                .child(
                    col()
                        .key("log-paths-tree")
                        .role("tree")
                        .label("Files and folders")
                        .w_full()
                        .h(240.0)
                        .shrink()
                        .gap(1.0)
                        .scroll(rune::ScrollSpec::default())
                        .children(candidates.iter().enumerate().map(|(i, c)| {
                            let on = checked.iter().any(|x| x == c);
                            let c2 = c.clone();
                            row()
                                .key(format!("log-paths-node-{i}"))
                                .role("checkbox")
                                .label(format!("{} {c}", if on { "checked" } else { "unchecked" }))
                                .a11y_selected(on)
                                .h(24.0)
                                .shrink()
                                .w_full()
                                .items_center()
                                .gap(6.0)
                                .pl(4.0)
                                .hover(t.bg_toolbar_hover)
                                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                                    log::push_or_toggle(&mut a.log_panel.filters.paths, &c2);
                                    a.log_panel.tab_rev += 1;
                                })
                                .child(
                                    row()
                                        .key(format!("log-paths-box-{i}"))
                                        .w(12.0)
                                        .h(12.0)
                                        .shrink()
                                        .radius(2.0)
                                        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                                        .fill(if on { t.accent } else { rune::Color::TRANSPARENT }),
                                )
                                .child(text(c.clone()).font(k.ty.ui).color(t.fg).truncate().label(c.clone()))
                        })),
                )
                .child(col().key("log-paths-checked").role("list").label("Checked paths").w_full().gap(2.0).children(
                    checked.iter().enumerate().map(|(i, x)| {
                        row()
                            .key(format!("log-paths-item-{i}"))
                            .role("listitem")
                            .label(x.clone())
                            .h(20.0)
                            .shrink()
                            .w_full()
                            .child(text(x.clone()).font(k.ty.small).color(t.fg).truncate().label(x.clone()))
                    }),
                ))
                .child(
                    row()
                        .key("log-paths-actions")
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            theme::dialog_button("Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.paths_open = false)
                                .build(k)
                                .key("log-paths-cancel"),
                        )
                        .child(
                            theme::dialog_button("OK")
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                    let sel = a.log_panel.filters.paths.clone();
                                    log::push_path_recent(&mut a.log_panel.path_recents, &sel);
                                    a.log_panel.paths_open = false;
                                    a.log_panel.rev += 1;
                                    app::log_persist(a);
                                })
                                .build(k)
                                .key("log-paths-ok"),
                        ),
                ),
        );
    layer.push(list);
}

fn header(key: &str, label: &str) -> rune_kit::MenuEntry {
    rune_kit::MenuEntry::item(MenuItem::new(label.to_string()).key(key.to_string()).aria_disabled(true))
}

fn check_item(key: &str, label: &str, on: bool) -> rune_kit::MenuEntry {
    let k = key.to_string();
    rune_kit::MenuEntry::item(
        MenuItem::new(label.to_string())
            .key(k.clone())
            .checked(on)
            .on_select_tx(move |a: &mut App, _tx| toggle_option(a, &k)),
    )
}

fn radio_item(key: &str, label: &str, on: bool, sort: &'static str) -> rune_kit::MenuEntry {
    rune_kit::MenuEntry::item(MenuItem::new(label.to_string()).key(key.to_string()).checked(on).on_select_tx(
        move |a: &mut App, _tx| {
            a.log_panel.opts.sort = sort;
            apply_options(a);
        },
    ))
}

fn action_item(_s: &App, id: &'static str, label: &str, key: &str, disabled: bool) -> rune_kit::MenuEntry {
    let l = crate::actions::label(id, label, false);
    let shortcut = crate::model::shortcut_label(id);
    let k2 = key.to_string();
    let mut item = MenuItem::new(l).key(k2).on_select_tx(move |a: &mut App, tx| app::dispatch(a, id, tx));
    if let Some(sc) = shortcut {
        item = item.shortcut(sc.to_string());
    }
    if disabled {
        item = item.aria_disabled(true);
    }
    rune_kit::MenuEntry::item(item)
}

/// The commit context menu (GitLog.tsx:1192-1230 single, :1153-1167 multi).
pub fn commit_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let p = &s.log_panel;
    let multi = p.selected.len() > 1;
    let has = p.lead.is_some();
    let mut out: Vec<rune_kit::MenuEntry> = Vec::new();
    out.push(action_item(
        s,
        "vcs.log.copyRevision",
        if multi { "Copy Revision Numbers" } else { "Copy Revision Number" },
        "log-menu-copy-revision",
        !has,
    ));
    let bookmarked = p.lead.as_ref().is_some_and(|id| p.bookmarks.contains_key(&log::Panel::bookmark_key(id)));
    out.push(mi(
        "log-menu-bookmark",
        if bookmarked { "Remove Commit Bookmark" } else { "Bookmark Commit" },
        move |a: &mut App, _tx| {
            let id = a.log_panel.lead.clone();
            let summary = a
                .log_panel
                .commits
                .iter()
                .find(|c| Some(&c.id) == id.as_ref())
                .map(|c| c.summary.clone())
                .unwrap_or_default();
            if let Some(id) = id {
                let key = log::Panel::bookmark_key(&id);
                log::toggle_bookmark(&mut a.log_panel.bookmarks, key, summary);
                save_bookmarks_now(a);
                app::log_persist(a);
                a.log_panel.tab_rev += 1;
            }
        },
    ));
    out.push(action_item(s, "vcs.log.copyMessage", "Copy Commit Message", "log-menu-copy-message", !has));
    out.push(action_item(s, "vcs.log.createPatch", "Create Patch…", "log-menu-create-patch", !has));
    out.push(action_item(s, "vcs.log.cherryPick", "Cherry-Pick", "log-menu-cherry", !has));
    if !multi {
        out.push(action_item(s, "vcs.log.goToParent", "Go to Parent Commit", "log-menu-parent", !has));
        out.push(action_item(s, "vcs.log.goToChild", "Go to Child Commit", "log-menu-child", !has));
        out.push(action_item(s, "vcs.log.browseAtRevision", "Browse Repository at Revision", "log-menu-browse", !has));
    } else {
        out.push(action_item(
            s,
            "vcs.log.compareVersions",
            "Compare Versions",
            "log-menu-compare",
            p.selected.len() != 2,
        ));
    }
    out.push(rune_kit::MenuEntry::Separator);
    out.push(action_item(s, "vcs.log.revert", "Revert Commits", "log-menu-revert", !has));
    out.push(action_item(s, "vcs.log.resetBranch", "Reset Current Branch to Here…", "log-menu-reset", !has));
    if !multi {
        out.push(action_item(s, "vcs.log.editMessage", "Edit Commit Message…", "log-menu-edit", !has));
        out.push(action_item(s, "vcs.log.fixup", "Fixup Commit", "log-menu-fixup", !has));
        out.push(action_item(s, "vcs.log.squashInto", "Squash Into Above", "log-menu-squash", !has));
        out.push(action_item(s, "vcs.log.drop", "Drop Commit", "log-menu-drop", !has));
        out.push(action_item(
            s,
            "vcs.log.interactiveRebase",
            "Interactively Rebase from Here…",
            "log-menu-rebase",
            !has,
        ));
    }
    out.push(rune_kit::MenuEntry::Separator);
    out.push(action_item(s, "vcs.log.newBranch", "New Branch on Commit…", "log-menu-new-branch", !has));
    out.push(action_item(s, "vcs.log.tag", "Tag…", "log-menu-tag", !has));
    out.push(action_item(s, "vcs.log.pushToHere", "Push All up to Here…", "log-menu-push-here", !has));
    out.push(rune_kit::MenuEntry::Separator);
    out.push(action_item(s, "vcs.log.external", "Open in External Tool", "log-menu-external", !has));
    out
}

/// The changed-file context menu (GitLog.tsx:2890-2933 order, W7 subset).
pub fn file_menu_entries(_s: &App) -> Vec<rune_kit::MenuEntry> {
    vec![
        mi("log-file-menu-diff", "Show Diff", |a: &mut App, tx| {
            let id = a.log_panel.lead.clone();
            let f = a.log_panel.file_sel.clone();
            open_file_diff(a, tx, id.as_deref(), f.as_deref(), false);
        }),
        mi("log-file-menu-local", "Compare with Local", |a: &mut App, tx| {
            let id = a.log_panel.lead.clone();
            let f = a.log_panel.file_sel.clone();
            let (Some(id), Some(key)) = (id, f) else { return };
            let root = a.root_path.clone();
            let data = diff::DiffData {
                path: format!("{root}/{key}").replace('\\', "/"),
                left: diff::DiffSide::Rev { rev: id.clone(), path: None, label: Some(id.chars().take(8).collect()) },
                right: diff::DiffSide::Worktree { label: None },
                line: None,
                line_side: None,
                title: None,
                reveal: None,
                embedded: false,
                mode: None,
                chain: Vec::new(),
            };
            app::open_diff(a, data, false, true, true);
            let _ = tx;
        }),
        mi("log-file-menu-before", "Compare Before with Local", |a: &mut App, tx| {
            app::show_status_info(a, "Compare Before with Local uses the parent revision (same flow)");
            let _ = tx;
        }),
        rune_kit::MenuEntry::Separator,
        mi("log-file-menu-get", "Get from Revision", |a: &mut App, _tx| {
            app::show_status_info(a, "Get from Revision: the confirm dialog + write lands with W17 (NOTE)");
        }),
    ]
}

/// Branch/tag context menu (branchMenu.ts:51-148; current-branch arm 74-85).
pub fn branch_menu_entries(s: &App, row_key: &str) -> Vec<rune_kit::MenuEntry> {
    let name: String = row_key
        .strip_prefix("b:")
        .or(row_key.strip_prefix("t:"))
        .or(row_key.strip_prefix("r:"))
        .unwrap_or(row_key)
        .to_string();
    let tag = row_key.starts_with("t:");
    let current = s.log_panel.branches.iter().any(|b| b.name == name && b.current);
    let mut out: Vec<rune_kit::MenuEntry> = Vec::new();
    if !current && !row_key.starts_with("r:") {
        let n = name.clone();
        out.push(mi("log-branch-menu-checkout", "Checkout", move |a: &mut App, tx| {
            let n = n.clone();
            app::checkout_branch(a, &n);
            let _ = tx;
            a.log_panel.rev += 1;
        }));
    }
    let n2 = name.clone();
    out.push(mi("log-branch-menu-new", format!("New Branch from '{name}'…"), move |a: &mut App, _tx| {
        a.log_panel.new_branch_start = Some(n2.clone());
        a.new_branch = Some(rune::TextEdit::default());
    }));
    if !current {
        let n = name.clone();
        out.push(mi("log-branch-menu-merge", "Merge", move |a: &mut App, _tx| {
            let n = n.clone();
            let current = a.engine.branch_label();
            let cur = if current.is_empty() { "HEAD".to_string() } else { current };
            app::spawn_git_notice(a, &format!("Merge {n} into {cur}"), move |e, _on| {
                match e.vcs_merge(&n) {
                    Ok(()) => Ok(notify::JobNotice::info(notify::merged_into(&n, &cur))),
                    Err(err) => {
                        // openConflictsInstead (branchOps.ts:225-230): a conflicted stop
                        // opens the conflicts flow, not an error balloon.
                        let conflicted = e
                            .vcs_status()
                            .map(|s| s.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted)))
                            .unwrap_or(false);
                        if conflicted {
                            return Ok(notify::JobNotice::None);
                        }
                        Err(err)
                    }
                }
            });
            a.log_panel.rev += 1;
        }));
        let n3 = name.clone();
        out.push(mi("log-branch-menu-rebase", "Rebase Current onto Selected", move |a: &mut App, _tx| {
            let n = n3.clone();
            let current = a.engine.branch_label();
            let cur = if current.is_empty() { "HEAD".to_string() } else { current };
            app::spawn_git_notice(a, &format!("Rebase {cur} onto {n}"), move |e, _on| match e.vcs_rebase(&n) {
                Ok(()) => Ok(notify::JobNotice::info(notify::rebased_onto(&cur, &n))),
                Err(err) => {
                    let conflicted = e
                        .vcs_status()
                        .map(|s| s.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted)))
                        .unwrap_or(false);
                    if conflicted {
                        return Ok(notify::JobNotice::None);
                    }
                    Err(err)
                }
            });
            a.log_panel.rev += 1;
        }));
    }
    out.push(rune_kit::MenuEntry::Separator);
    let n4 = name.clone();
    out.push(mi("log-branch-menu-history", "Show History", move |a: &mut App, _tx| {
        a.log_panel.filters.branches = vec![n4.clone()];
        a.log_panel.rev += 1;
    }));
    let n5 = name.clone();
    out.push(mi("log-branch-menu-diff", "Show Diff with Working Tree", move |a: &mut App, tx| {
        let _ = tx;
        app::show_status_info(a, &format!("Branch diff of {} opens the comparison flow with W17 (NOTE)", n5.clone()));
    }));
    if tag {
        let n = name.clone();
        out.push(mi("log-branch-menu-delete", "Delete", move |a: &mut App, _tx| {
            let n = n.clone();
            // branchOps.ts:387-421: key vcs.deletedTag.{name}; Restore (runOp "Restore tag
            // {n}" -> "Restored tag {n}") and, when remotes exist, the remote deletion.
            let remotes: Vec<String> = a
                .branches
                .iter()
                .filter(|b| b.remote)
                .filter_map(|b| b.name.split('/').next().map(str::to_string))
                .collect::<Vec<_>>()
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect();
            app::spawn_git_notice(a, &format!("Delete tag {n}"), move |e, _on| {
                let deleted = e.vcs_delete_tag_restorable(&n)?;
                let mut actions = vec![notify::Action {
                    label: "Restore".into(),
                    run: notify::ActionRun::RestoreTag(deleted.clone()),
                }];
                if !remotes.is_empty() {
                    actions.push(notify::Action {
                        label: if remotes.len() == 1 { "Delete on Remote".into() } else { "Delete on Remotes".into() },
                        run: notify::ActionRun::DeleteTagOnRemotes { tag: n.clone(), remotes: remotes.clone() },
                    });
                }
                Ok(notify::JobNotice::Info {
                    title: notify::deleted_tag(&n),
                    body: None,
                    key: Some(notify::deleted_tag_key(&n)),
                    actions,
                })
            });
            a.log_panel.rev += 1;
        }));
    } else if !current {
        let n = name.clone();
        out.push(mi("log-branch-menu-delete", "Delete", move |a: &mut App, _tx| {
            let n = n.clone();
            // D-73 #2 (hotfix-6): the entry now runs deleteHoldingWorktree's card first
            // (branchOps.ts:332-333) when a worktree holds the branch; the proven lane
            // (runOp + Restore balloon, :334-373) is app::delete_branch_lane, reused
            // verbatim for the no-worktree case and after the card's OK chain.
            app::ask_delete_branch(a, &n);
        }));
        let n = name.clone();
        out.push(mi("log-branch-menu-rename", "Rename…", move |a: &mut App, _tx| {
            a.log_panel.rename_branch = Some(n.clone());
            a.log_panel.rename_edit = rune::TextEdit::default();
        }));
    } else {
        let n = name.clone();
        out.push(mi("log-branch-menu-rename", "Rename…", move |a: &mut App, _tx| {
            a.log_panel.rename_branch = Some(n.clone());
            a.log_panel.rename_edit = rune::TextEdit::default();
        }));
    }
    let _ = name;
    out
}

/// One commit's balloon label (operations.tsx:276): `short(id) \u{201c}summary\u{201d}`.
fn commit_label_for(p: &log::Panel, id: &str) -> String {
    match p.commits.iter().find(|c| c.id == id) {
        Some(c) => notify::commit_label(&c.id.chars().take(8).collect::<String>(), &c.summary),
        None => id.chars().take(8).collect(),
    }
}

/// A stopped-on-conflicts operation is not an error balloon (branchOps.ts:225-230, the
/// runOp `onError: openConflictsInstead` arm): the conflicts flow answers instead.
fn conflicted(e: &crate::engine::Engine) -> bool {
    e.vcs_status().map(|st| st.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted))).unwrap_or(false)
}

fn graph_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let o = s.log_panel.opts;
    vec![
        header("log-graph-menu-sort", "Sort"),
        radio_item("log-graph-menu-sort-date", "By Commit Date", o.sort == "date", "date"),
        radio_item("log-graph-menu-sort-topo", "Topologically", o.sort == "topo", "topo"),
        radio_item("log-graph-menu-sort-standard", "Incoming Commits First", o.sort == "standard", "standard"),
        rune_kit::MenuEntry::Separator,
        header("log-graph-menu-options", "Options"),
        check_item("log-graph-menu-first-parent", "First Parent", o.first_parent),
        check_item("log-graph-menu-no-merges", "No Merges", o.no_merges),
        check_item("log-graph-menu-collapse", "Collapse Linear Branches", o.collapse_linear),
        check_item("log-graph-menu-linearize", "Linearize merges", false),
    ]
}

fn view_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let o = s.log_panel.opts;
    vec![
        header("log-view-menu-show", "Show"),
        check_item("log-view-menu-compact-refs", "Compact References View", o.compact_refs),
        check_item("log-view-menu-tag-names", "Tag Names", o.tag_names),
        check_item("log-view-menu-long-edges", "Long Edges", o.long_edges),
        check_item("log-view-menu-commit-timestamp", "Commit Timestamp", o.commit_timestamp),
        check_item("log-view-menu-refs-left", "References on the Left", o.refs_on_left),
        check_item("log-view-menu-details", "Details", o.show_details),
        check_item("log-view-menu-branches", "Branches", o.show_branches),
        check_item("log-view-menu-author", "Author", o.show_author),
        check_item("log-view-menu-date", "Date", o.show_date),
        check_item("log-view-menu-hash", "Hash", o.show_hash),
        rune_kit::MenuEntry::Separator,
        header("log-view-menu-highlight", "Highlight"),
        check_item("log-view-menu-mine", "My Commits", o.highlight_mine),
        check_item("log-view-menu-merges", "Merge Commits", o.highlight_merges),
        check_item("log-view-menu-current", "Current Branch", o.highlight_current_branch),
    ]
}

fn bookmark_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let mut v: Vec<rune_kit::MenuEntry> = s
        .log_panel
        .bookmarks
        .iter()
        .take(30)
        .map(|(key, summary)| {
            let k2 = key.clone();
            rune_kit::MenuEntry::item(
                MenuItem::new(summary.clone())
                    .key(format!("log-bookmark-menu-{}", short_key(&k2)))
                    .on_select_tx(move |a: &mut App, tx| reveal_key(a, tx, &k2)),
            )
        })
        .collect();
    if v.is_empty() {
        v.push(header("log-bookmark-menu-empty", "No bookmarked commits"));
    }
    v
}

fn short_key(k: &str) -> String {
    k.chars().take(8).collect()
}

fn reveal_key(a: &mut App, _tx: &mut rune::Tx, key: &str) {
    a.log_panel.bookmark_menu.close();
    app::log_go_to_ref(a, key);
}

fn user_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let p = &s.log_panel;
    let mut out: Vec<rune_kit::MenuEntry> = Vec::new();
    for (i, set) in p
        .recents
        .iter()
        .filter_map(|f| if f.authors.is_empty() { None } else { Some(f.authors.clone()) })
        .take(5)
        .enumerate()
    {
        let label = set.join(", ");
        out.push(mi(&format!("log-user-menu-recent-{i}"), label.clone(), move |a: &mut App, _tx| {
            a.log_panel.filters.authors = set.clone();
            a.log_panel.rev += 1;
        }));
    }
    out.push(mi("log-user-menu-me", "me", |a: &mut App, _tx| {
        a.log_panel.filters.authors = vec!["ME".into()];
        a.log_panel.rev += 1;
    }));
    for (i, u) in p.users.iter().take(30).enumerate() {
        let label = u.clone();
        out.push(rune_kit::MenuEntry::item(
            MenuItem::new(label.clone())
                .key(format!("log-user-menu-{i}"))
                .checked(s.log_panel.filters.authors.iter().any(|a| a == u))
                .on_select_tx(move |a: &mut App, _tx| {
                    a.log_panel.filters.authors = vec![label.clone()];
                    a.log_panel.rev += 1;
                }),
        ));
    }
    out.push(rune_kit::MenuEntry::Separator);
    out.push(mi("log-user-menu-select", "Select…", |a: &mut App, _tx| {
        app::show_status_info(a, "Free-text author chooser: the typed popup covers the common case (NOTE)");
    }));
    out
}

fn date_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let now = s.log_panel.now_ms.max(1.0);
    let mut out: Vec<rune_kit::MenuEntry> = Vec::new();
    for (i, (label, days)) in log::DATE_OPTIONS.into_iter().enumerate() {
        let after = now - days * log::DAY_MS;
        let l = label.to_string();
        out.push(rune_kit::MenuEntry::item(
            MenuItem::new(l.clone())
                .key(format!("log-date-menu-{i}"))
                .checked(s.log_panel.filters.date.as_ref().is_some_and(|d| d.label == l))
                .on_select_tx(move |a: &mut App, _tx| {
                    a.log_panel.filters.date =
                        Some(log::LogDate { label: l.clone(), after: Some(after), before: None });
                    a.log_panel.rev += 1;
                }),
        ));
    }
    out.push(rune_kit::MenuEntry::Separator);
    out.push(mi("log-date-menu-select", "Select…", |a: &mut App, _tx| {
        let after = a.log_panel.now_ms - 7.0 * log::DAY_MS;
        let before = a.log_panel.now_ms;
        a.log_panel.filters.date = Some(log::LogDate {
            label: log::date_range_label(Some(after), Some(before)),
            after: Some(after),
            before: Some(before),
        });
        a.log_panel.rev += 1;
    }));
    out
}

fn paths_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let mut out: Vec<rune_kit::MenuEntry> = Vec::new();
    for (i, set) in s.log_panel.path_recents.iter().take(5).enumerate() {
        let label = set.join(", ");
        let s2 = set.clone();
        out.push(mi(&format!("log-paths-menu-recent-{i}"), label.clone(), move |a: &mut App, _tx| {
            a.log_panel.filters.paths = s2.clone();
            a.log_panel.rev += 1;
        }));
    }
    out.push(mi("log-paths-menu-select", "Select Folders…", |a: &mut App, _tx| {
        a.log_panel.paths_menu.close();
        a.log_panel.paths_open = true;
    }));
    out
}

fn recent_menu_entries(s: &App) -> Vec<rune_kit::MenuEntry> {
    let p = &s.log_panel;
    let mut out: Vec<rune_kit::MenuEntry> = Vec::new();
    out.push(mi("log-recent-menu-clear", "All commits", |a: &mut App, _tx| {
        a.log_panel.recents.push(a.log_panel.filters.clone());
        if a.log_panel.recents.len() > 10 {
            a.log_panel.recents.remove(0);
        }
        a.log_panel.filters = log::LogFilters::default();
        a.log_panel.rev += 1;
    }));
    for (i, f) in p.recents.iter().rev().take(10).enumerate() {
        let label = log::recent_label(f);
        let f2 = f.clone();
        out.push(mi(&format!("log-recent-menu-{i}"), label.clone(), move |a: &mut App, _tx| {
            a.log_panel.filters = f2.clone();
            a.log_panel.rev += 1;
        }));
    }
    out
}

/// The Branch filter popup (BranchFilterPopup.tsx: width 360, search + rows 24px,
/// "Select…" footer). Mounted as a positioned layer while `branch_popup` is open.
fn branch_popup(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let p = &s.log_panel;
    let query = p.popup_field.text.clone();
    let sel = p.filters.branches.clone();
    let mut names: Vec<String> =
        p.branches.iter().filter(|b| !b.name.ends_with("/HEAD")).map(|b| b.name.clone()).collect();
    names.sort();
    let filtered: Vec<String> = names
        .into_iter()
        .filter(|n| query.is_empty() || n.to_lowercase().contains(&query.to_lowercase()))
        .take(24)
        .collect();
    let mut list = col()
        .key("log-branch-popup")
        .role("dialog")
        .label("Filter by Branch")
        .absolute(120.0, 90.0)
        .w(360.0)
        .shrink()
        .gap(2.0)
        .pl(6.0)
        .pr(6.0)
        .pt(6.0)
        .pb(6.0)
        .radius(theme::radius_popup())
        .fill(t.bg_popup)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
        .child(
            TextInput::new(&s.log_panel.popup_field)
                .label("Search branches")
                .placeholder("Search branches")
                .plain()
                .width(None)
                .on_edit(|a: &mut App| &mut a.log_panel.popup_field)
                .build(k)
                .key("log-branch-popup-search")
                .h(24.0)
                .shrink()
                .w_full(),
        );
    list = list.child(
        row()
            .key("log-branch-popup-head")
            .role("option")
            .label("HEAD")
            .a11y_selected(sel.iter().any(|b| b == "HEAD"))
            .h(24.0)
            .shrink()
            .w_full()
            .pl(6.0)
            .items_center()
            .fill(if sel.iter().any(|b| b == "HEAD") { t.bg_toolbar_selected } else { rune::Color::TRANSPARENT })
            .hover(t.bg_toolbar_hover)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                log::push_or_toggle(&mut a.log_panel.filters.branches, "HEAD");
                a.log_panel.rev += 1;
            })
            .child(text("HEAD").font(k.ty.ui).color(t.fg).label("HEAD")),
    );
    for (i, n) in filtered.iter().enumerate() {
        let n2 = n.clone();
        list = list.child(
            row()
                .key(format!("log-branch-popup-row-{i}"))
                .role("option")
                .label(n.clone())
                .a11y_selected(sel.iter().any(|b| b == n))
                .h(24.0)
                .shrink()
                .w_full()
                .pl(14.0)
                .items_center()
                .fill(if sel.contains(&n2) { t.bg_toolbar_selected } else { rune::Color::TRANSPARENT })
                .hover(t.bg_toolbar_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    log::push_or_toggle(&mut a.log_panel.filters.branches, &n2);
                    a.log_panel.rev += 1;
                })
                .child(text(n.clone()).font(k.ty.ui).color(t.fg).truncate().label(n.clone())),
        );
    }
    list = list.child(
        Button::new("Select…")
            .variant(ButtonVariant::Ghost)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                app::show_status_info(a, "The choose-many dialog (free-text ranges) lands with W17 (NOTE)");
            })
            .build(k)
            .key("log-branch-popup-select"),
    );
    let backdrop = col()
        .key("log-branch-popup-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.branch_popup.close())
        .child(list);
    layer.push(backdrop);
}

/// Go to Hash/Branch/Tag dialog (historyActions.tsx:255-274; GitLog.tsx:1058; key
/// Ctrl+F via vcs.log.goToRef). Enter → reveal or engine seek; the not-found
/// notification text is verbatim: "'X' was not found in the log".
fn goto_card(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let err = s.log_panel.goto_error.clone();
    let card = col()
        .key("log-goto-dialog")
        .role("dialog")
        .label("Go to Hash/Branch/Tag")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
            a.log_panel.goto_open = false;
            a.log_panel.goto_error = None;
        })
        .child(
            col()
                .key("log-goto-card")
                .w(520.0)
                .shrink()
                .gap(10.0)
                .pl(16.0)
                .pr(16.0)
                .pt(16.0)
                .pb(16.0)
                // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text("Go to Hash/Branch/Tag")
                        .key("log-goto-title")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("Go to Hash/Branch/Tag"),
                )
                .child(
                    TextInput::new(&s.log_panel.goto_edit)
                        .label("Enter hash or branch/tag name")
                        .placeholder("Enter hash or branch/tag name")
                        .plain()
                        .width(None)
                        .on_edit(|a: &mut App| &mut a.log_panel.goto_edit)
                        // W7 fix (21): Enter must go through the kit's submit path. An
                        // `on_key` chained on the WRAPPER after build never fires while the
                        // inner shared `input` node holds focus (g21 dump: text typed, dialog
                        // still open). on_submit/on_key_preview are the W4-proven pair.
                        .on_submit(|a: &mut App, _tx: &mut rune::Tx| {
                            let v = a.log_panel.goto_edit.text.trim().to_string();
                            if !v.is_empty() {
                                app::log_go_to_ref(a, &v);
                            }
                        })
                        .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                            if matches!(ev.key, Key::Escape) {
                                a.log_panel.goto_open = false;
                                return true;
                            }
                            false
                        })
                        .build(k)
                        .key("log-goto-input")
                        .h(28.0)
                        .shrink()
                        .w_full(),
                )
                .children(err.map(|e| {
                    text(e.clone()).key("log-goto-error").role("alert").font(k.ty.small).color(t.danger).label(e)
                })),
        );
    layer.push(card);
}

/// The Tag dialog (vcs_create_tag on the selected commit).
/// The Create button's lane, lifted so the menu dispatch (`vcs.newTag` via Git > New Tag…) and
/// the card share one code path (operations.tsx:426-427: runOp `Create tag {name}`; success
/// `Created tag {name} on {short}`).
pub fn create_tag(a: &mut App) {
    let name = a.log_panel.tag_edit.text.trim().to_string();
    let commit = a.log_panel.tag_commit.clone();
    a.log_panel.tag_open = false;
    if name.is_empty() {
        return;
    }
    if let Some(commit) = commit {
        let on_short = commit.chars().take(8).collect::<String>();
        app::spawn_git_notice(a, &format!("Create tag {name}"), move |e, _on| {
            e.vcs_create_tag(&name, &commit, None)?;
            Ok(notify::JobNotice::info(notify::created_tag(&name, Some(&on_short))))
        });
        a.log_panel.rev += 1;
    }
}

fn tag_card(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let card = col()
        .key("log-tag-dialog")
        .role("dialog")
        .label("Create Tag")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.tag_open = false)
        .child(
            col()
                .key("log-tag-card")
                .w(420.0)
                .shrink()
                .gap(10.0)
                .pl(16.0)
                .pr(16.0)
                .pt(16.0)
                .pb(16.0)
                // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text("Create Tag").key("log-tag-title").font(k.ty.ui_medium).color(t.fg_strong).label("Create Tag"),
                )
                .child(
                    TextInput::new(&s.log_panel.tag_edit)
                        .label("Tag name")
                        .placeholder("Tag name")
                        .plain()
                        .width(None)
                        .on_edit(|a: &mut App| &mut a.log_panel.tag_edit)
                        .build(k)
                        .key("log-tag-input")
                        .h(28.0)
                        .shrink()
                        .w_full(),
                )
                .child(
                    row()
                        .key("log-tag-actions")
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            theme::dialog_button("Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.tag_open = false)
                                .build(k)
                                .key("log-tag-cancel"),
                        )
                        .child(
                            theme::dialog_button("Create")
                                .variant(ButtonVariant::Submit)
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| create_tag(a))
                                .build(k)
                                .key("log-tag-create"),
                        ),
                ),
        );
    layer.push(card);
}

/// Rename branch inline dialog (W5 reused the same card shape; here the log's branch
/// menu opens it with the target pre-known).
fn rename_card(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let from = s.log_panel.rename_branch.clone().unwrap_or_default();
    let card = col()
        .key("log-rename-dialog")
        .role("dialog")
        .label(format!("Rename Branch {from}"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.rename_branch = None)
        .child(
            col()
                .key("log-rename-card")
                .w(420.0)
                .shrink()
                .gap(10.0)
                .pl(16.0)
                .pr(16.0)
                .pt(16.0)
                .pb(16.0)
                // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text(format!("Rename Branch {from}"))
                        .key("log-rename-title")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label(format!("Rename Branch {from}")),
                )
                .child(
                    TextInput::new(&s.log_panel.rename_edit)
                        .label("New name")
                        .placeholder("New name")
                        .plain()
                        .width(None)
                        .on_edit(|a: &mut App| &mut a.log_panel.rename_edit)
                        .build(k)
                        .key("log-rename-input")
                        .h(28.0)
                        .shrink()
                        .w_full(),
                )
                .child(
                    row()
                        .key("log-rename-actions")
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            theme::dialog_button("Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.log_panel.rename_branch = None)
                                .build(k)
                                .key("log-rename-cancel"),
                        )
                        .child(
                            theme::dialog_button("Rename")
                                .variant(ButtonVariant::Submit)
                                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                                    let to = a.log_panel.rename_edit.text.trim().to_string();
                                    a.log_panel.rename_branch = None;
                                    if !to.is_empty() {
                                        let from = from.clone();
                                        // branchOps.ts:271-272: runOp `Rename branch {from}`, success
                                        // `Renamed branch {from} to {to}`.
                                        let from_name = from.clone();
                                        app::spawn_git_notice(a, &format!("Rename branch {from}"), move |e, _on| {
                                            e.vcs_rename_branch(&from, &to)?;
                                            Ok(notify::JobNotice::info(notify::renamed_branch(&from_name, &to)))
                                        });
                                        a.log_panel.rev += 1;
                                    }
                                })
                                .build(k)
                                .key("log-rename-ok"),
                        ),
                ),
        );
    layer.push(card);
}

// ---- option plumbing shared with app.rs ---------------------------------------

fn toggle_option(a: &mut App, key: &str) {
    let o = &mut a.log_panel.opts;
    match key {
        "log-graph-menu-first-parent" => o.first_parent = !o.first_parent,
        "log-graph-menu-no-merges" => o.no_merges = !o.no_merges,
        "log-graph-menu-collapse" => o.collapse_linear = !o.collapse_linear,
        "log-graph-menu-linearize" => {
            app::show_status_info(a, "Linearize merges (JetBrains Bek fragments) is not ported (NOTE in coverage)");
            return;
        }
        "log-view-menu-compact-refs" => o.compact_refs = !o.compact_refs,
        "log-view-menu-tag-names" => o.tag_names = !o.tag_names,
        "log-view-menu-long-edges" => o.long_edges = !o.long_edges,
        "log-view-menu-commit-timestamp" => o.commit_timestamp = !o.commit_timestamp,
        "log-view-menu-refs-left" => o.refs_on_left = !o.refs_on_left,
        "log-view-menu-details" => o.show_details = !o.show_details,
        "log-view-menu-branches" => o.show_branches = !o.show_branches,
        "log-view-menu-author" => o.show_author = !o.show_author,
        "log-view-menu-date" => o.show_date = !o.show_date,
        "log-view-menu-hash" => o.show_hash = !o.show_hash,
        "log-view-menu-mine" => o.highlight_mine = !o.highlight_mine,
        "log-view-menu-merges" => o.highlight_merges = !o.highlight_merges,
        "log-view-menu-current" => o.highlight_current_branch = !o.highlight_current_branch,
        _ => return,
    }
    apply_options(a);
}

/// Persists the options + reloads when a QUERY option moved (logOptions.ts:185-195).
pub fn apply_options(a: &mut App) {
    let before = a.log_panel.opts;
    let dir = a.engine.config_dir().to_path_buf();
    log::save_options(&dir, &before);
    a.log_panel.graph_for_len = 0;
    // Graph options rerun the query when they change the set (sort/firstParent/
    // noMerges); presentation options just relayout.
    let _ = before;
    a.log_panel.rev += 1;
}

/// Persists the bookmark map into the recents dir (the reference's localStorage
/// session blob — declared deviation).
pub fn save_bookmarks_now(a: &App) {
    let dir = a.engine.config_dir().to_path_buf();
    log::save_bookmarks(&dir, &a.log_panel.bookmarks);
}

#[cfg(test)]
mod tests_view {
    use super::*;

    #[test]
    fn w7_lane_palette_order_matches_spec() {
        let p = lane_palette();
        // S-1 (hotfix-17a): encode through rune's sRGB read-back (the --tree dump lane's own
        // Color::hex, quantized on its first 6 chars) — the old raw (c.r*255) closure quantized
        // LINEAR fields and re-broke parity inside the test. The "3871e1/73bd79/f57e84" pins are
        // the authored tokens.css hexes again (graph.ts:577-586 cycle order, unchanged).
        let hex = |c: rune::Color| c.hex()[1..7].to_string();
        assert_eq!(hex(p[0]), "3871e1", "--accent leads the cycle (graph.ts:577)");
        assert_eq!(hex(p[1]), "73bd79", "--vcs-added second");
        assert_eq!(hex(p[7]), "f57e84", "--danger last");
        assert_eq!(p.len(), 8);
    }

    #[test]
    fn w7_shape_painter_emits_ops() {
        // The pure model feeds the painter: a merge DAG must produce strokes + fills.
        let mk = |id: &str, parents: &[&str]| ide_vcs::Commit {
            id: id.into(),
            short_id: id.into(),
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
        };
        let commits = vec![mk("m", &["b", "f"]), mk("f", &["a"]), mk("b", &["a"]), mk("a", &[])];
        let rows = log::layout_graph(&commits, &log::LogOptions::default(), &HashSet::new());
        let sh = log::paint_row_shape(&rows[0], true, None, &lane_palette());
        // The dump-visible proof is that geometry exists at all (non-empty op list).
        assert!(!sh.is_empty(), "the HEAD row paints shapes");
    }

    #[test]
    fn w7_local_string_shape() {
        // Literals kept verbatim, now pinned on the offset-injected seam (offset 0 = the
        // frame they were written against) so the suite does not flake on other zones.
        let epoch = 0.0;
        let y1_0724 = 365.0 * 86_400_000.0 + 7.0 * 3_600_000.0 + 24.0 * 60_000.0;
        let y1_1724 = 365.0 * 86_400_000.0 + 17.0 * 3_600_000.0 + 24.0 * 60_000.0;
        assert_eq!(local_string_at(epoch, 0), "1970-01-01 00:00");
        assert_eq!(local_string_at(y1_0724, 0), "1971-01-01 07:24");
        // Same instants under the old hardcoded +08:00: the clock shifts 8 h and the third
        // case crosses local midnight into the next calendar day.
        assert_eq!(local_string_at(epoch, 28_800), "1970-01-01 08:00");
        assert_eq!(local_string_at(y1_0724, 28_800), "1971-01-01 15:24");
        assert_eq!(local_string_at(y1_1724, 0), "1971-01-01 17:24");
        assert_eq!(local_string_at(y1_1724, 28_800), "1971-01-02 01:24");
        // Live wrapper resolves the machine offset (zone-agnostic meta assertion).
        let ms = 1_704_486_600_000.0;
        assert_eq!(local_string(ms), local_string_at(ms, crate::log::local_offset_secs()));
    }
}
