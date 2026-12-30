//! V5 W3 (gap G4): the Project tool-window chrome — the "Project ▾" title switcher, the tree
//! toolbar, the ⋮ options rows, the lazy file tree body (rows, icons, VCS colours, inline
//! editor) and its context menu. Module of the app: every helper drives the same [`App`] state.
//! Ported file-for-file from `src/workbench/toolwindows/ToolWindows.tsx` (HeaderRow 689-752,
//! ToolWindowActionsBar 633-687) and `src/features/project-tree/{HeaderActions.tsx,
//! ProjectView.tsx,contextMenu.ts}`; labels resolve through the en.json text catalog keys the
//! reference passes to `tx()` (English identity, g04-125).

use rune::{El, HasPopup, Icon, Key, KeyEvent, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{ButtonVariant, Kit, Menu, MenuEntry, MenuItem, Placement, TextInput};

use crate::app::{
    App, EditingKind, TreeCmd, notify, open_file_in_tree, read_dir, save_tw_layout, tree_activate, tree_begin_delete,
    tree_begin_new, tree_begin_rename, tree_build, tree_bump, tree_collapse_all, tree_commit_delete,
    tree_commit_rename, tree_copy_paths, tree_copy_selection, tree_expand_all, tree_key, tree_paste, tree_reveal,
    tree_select, tree_select_opened, tree_selected_nodes, tree_toggle, tree_type, tree_visible,
};
use crate::{fileicons, icons, model, theme, tree};

/// The tree toolbar + title switcher live in the tool-window header (the reference renders the
/// pane's `headerActions` inside the header row, ToolWindows.tsx:657/749).
pub fn project_header(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let mode_label = tree::VIEW_MODES.iter().find(|(id, _)| *id == s.tree_mode).map(|(_, l)| *l).unwrap_or("Project");
    // "Project ▾": label = current mode + chevron-down 12 (useProjectTitleMenu,
    // HeaderActions.tsx:7-19; ToolWindows.tsx:723-742, menu aria-label "Project views").
    let title_btn = Menu::new("tw-project-title-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
        .label("Project views")
        .trigger(
            row()
                .key("tw-project-title")
                .role("button")
                .label(mode_label.to_string())
                .has_popup(HasPopup::Menu)
                .expanded(s.tree_title_menu.is_open())
                .gap(4.0)
                .items_center()
                .pl(4.0)
                .pr(4.0)
                .h(24.0)
                .shrink()
                .radius(4.0)
                .child(
                    text(mode_label.to_string())
                        .font(k.ty.ui_medium)
                        .color(t.fg_emphasis)
                        .label(mode_label.to_string()),
                )
                .child(glyph(&icons::CHEVRON_DOWN, 12.0).color(t.fg_muted))
                .hover(t.bg_toolbar_hover),
        )
        .open_state(&s.tree_title_menu, |a: &mut App| &mut a.tree_title_menu)
        .placement(Placement::BottomStart)
        .min_width(220.0);
    let title = arm_menu(s, "tw-project-title-menu", title_btn, project_title_menu(s)).build(k, layer);
    // Select Opened File hides while Always Select Opened File keeps the tree in sync
    // (HeaderActions.tsx:42,45 — g04-26 note); Expand All / Collapse All always render.
    let locate = (!s.tree_options.autoscroll_from_source).then(|| {
        icon_tool("locate", "Select Opened File", None, &icons::LOCATE, |a: &mut App, _tx| tree_select_opened(a))
    });
    let expand = icon_tool(
        "expand-all",
        "Expand All",
        model::shortcut_label("project.expandAll"),
        &icons::EXPAND_ALL,
        |a: &mut App, _tx| crate::app::tree_expand_all(a),
    );
    let collapse = icon_tool(
        "collapse-all",
        "Collapse All",
        model::shortcut_label("project.collapseAll"),
        &icons::COLLAPSE_ALL,
        |a: &mut App, _tx| crate::app::tree_collapse_all(a),
    );
    let mut actions = row().key("tw-project-header-actions").gap(2.0).items_center().shrink();
    if let Some(l) = locate {
        actions = actions.child(l);
    }
    actions = actions.child(expand).child(collapse);
    row()
        .key("tw-project-headerrow")
        .label("Project")
        .w_full()
        .h(if s.compact { 32.0 } else { 40.0 })
        .shrink()
        .gap(6.0)
        .pl(8.0)
        .pr(6.0)
        .items_center()
        .child(title)
        .child(actions)
        .child(row().key("tw-project-header-spacer").grow(1.0).w_full())
        .child(crate::app::tw_corner_actions(s, k, layer, "project"))
        // g04-108: double-click on the header toggles maximize (ToolWindows.tsx:713).
        .on_double_press(|a: &mut App, _tx: &mut rune::Tx| {
            a.tw.toggle_maximized(model::Anchor::Left);
            save_tw_layout(a);
        })
}

/// The "Project ▾" items: every VIEW_MODES entry except Unity (hidden without unity project
/// info, HeaderActions.tsx:12), checked = current mode (g04-3..8).
pub fn project_title_menu(s: &App) -> Vec<MenuEntry> {
    tree::VIEW_MODES
        .iter()
        .filter(|(id, _)| *id != "unity")
        .map(|(id, label)| {
            let mode: &'static str = match *id {
                "project" => "project",
                "projectFiles" => "projectFiles",
                "openFiles" => "openFiles",
                "changedFiles" => "changedFiles",
                _ => "scratches",
            };
            let shown = label.to_string();
            let current = s.tree_mode == mode;
            MenuEntry::item(
                MenuItem::new(shown.clone())
                    .key(format!("tw-project-view-{mode}"))
                    .checked(current)
                    .on_select(move |a: &mut App| {
                        // setViewMode (store.ts:345-360): only the project pane lists the file
                        // tree here; the filtered panes need the editor/log feature set (later
                        // slices) — picking one says so (NOTE in coverage).
                        if mode == "project" {
                            if a.tree_mode != "project" {
                                a.tree_mode = "project";
                                crate::app::tree_init(a);
                            }
                        } else {
                            notify(a, &format!("The \u{201c}{shown}\u{201d} pane lists the editor/log feature set (later slices); the tree keeps showing Project"));
                        }
                    }),
            )
        })
        .collect()
}

/// One header icon button (IconButton size small = 20×20 box with a 14px glyph, g04-9; the
/// shortcut rides in the aria label — rune has no hover-timer tooltips, NOTE).
fn icon_tool(
    key: &str,
    label: &str,
    shortcut: Option<&'static str>,
    icon: &'static Icon,
    press: fn(&mut App, &mut rune::Tx),
) -> El {
    let t = theme::tokens();
    let aria = match shortcut {
        Some(sc) => format!("{label} ({sc})"),
        None => label.to_string(),
    };
    row()
        .key(format!("tw-project-tool-{key}"))
        .role("button")
        .label(aria.clone())
        .help(aria)
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(icon, 14.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| press(a, tx))
}

/// The ⋮ menu's project rows (useProjectHeaderMenu, HeaderActions.tsx:67-90): Appearance
/// toggles, the sort radio group, Behavior toggles (g04-14..23).
pub fn project_options_entries(s: &App) -> Vec<MenuEntry> {
    let mut out: Vec<MenuEntry> = Vec::new();
    out.push(header_row("appearance", "Appearance"));
    // The unity-only toggles (Show Meta / Show Generated Files, g04-15/16) stay hidden while
    // mode != unity (HeaderActions.tsx:69-77) — the shell has no unity project source.
    out.push(option_toggle(s, "showHidden", "Show Hidden Files", |o| o.show_hidden, |o, v| o.show_hidden = v));
    out.push(option_toggle(s, "showExcluded", "Show Excluded Files", |o| o.show_excluded, |o, v| o.show_excluded = v));
    out.push(option_toggle(s, "showMembers", "Show Members", |o| o.show_members, |o, v| o.show_members = v));
    out.push(option_toggle(s, "compact", "Compact Middle Packages", |o| o.compact, |o, v| o.compact = v));
    out.push(option_toggle(s, "foldersFirst", "Sort Folders First", |o| o.folders_first, |o, v| o.folders_first = v));
    out.push(MenuEntry::Separator);
    for (key, label, want) in [
        ("name", "Sort by Name", tree::SortBy::Name),
        ("type", "Sort by Type", tree::SortBy::Type),
        ("modified", "Sort by Modification Time", tree::SortBy::Modified),
    ] {
        let on = s.tree_options.sort_by == want;
        out.push(MenuEntry::item(
            MenuItem::new(label.to_string()).key(format!("tw-project-sort-{key}")).checked(on).on_select(
                move |a: &mut App| {
                    a.tree_options.sort_by = want;
                    save_tree_options_pub(a);
                },
            ),
        ));
    }
    out.push(MenuEntry::Separator);
    out.push(header_row("behavior", "Behavior"));
    out.push(option_toggle(
        s,
        "autoscrollFromSource",
        "Always Select Opened File",
        |o| o.autoscroll_from_source,
        |o, v| o.autoscroll_from_source = v,
    ));
    out.push(option_toggle(
        s,
        "autoscrollToSource",
        "Autoscroll to Source",
        |o| o.autoscroll_to_source,
        |o, v| o.autoscroll_to_source = v,
    ));
    out.push(option_toggle(
        s,
        "singleClickOpen",
        "Open Files with Single Click",
        |o| o.single_click_open,
        |o, v| o.single_click_open = v,
    ));
    out.push(option_toggle(
        s,
        "singleClickExpand",
        "Expand Directories with Single Click",
        |o| o.single_click_expand,
        |o, v| o.single_click_expand = v,
    ));
    out.push(option_toggle(s, "previewTab", "Enable Preview Tab", |o| o.preview_tab, |o, v| o.preview_tab = v));
    out
}

/// A non-selectable section header (Menu.tsx kind header, g04-14): rune has no header rows, so
/// a disabled row carries the title (aria stands in, NOTE).
fn header_row(key: &str, label: &str) -> MenuEntry {
    MenuEntry::item(MenuItem::new(label.to_string()).key(format!("tw-project-opt-{key}")).aria_disabled(true))
}

/// One option toggle ({ id: key, label, checked, run } — HeaderActions.tsx:92-94; setViewOption
/// persists the whole blob, store.ts:405-409).
fn option_toggle(
    s: &App,
    key: &str,
    label: &str,
    get: fn(&tree::TreeOptions) -> bool,
    set: fn(&mut tree::TreeOptions, bool),
) -> MenuEntry {
    let on = get(&s.tree_options);
    let label = label.to_string();
    let key = key.to_string();
    MenuEntry::item(
        MenuItem::new(label.clone())
            .key(format!("tw-project-opt-{key}"))
            .checked(on)
            .help(format!("{label} ({key})"))
            .on_select(move |a: &mut App| {
                let next = !get(&a.tree_options);
                set(&mut a.tree_options, next);
                save_tree_options_pub(a);
                // Visibility/sort changed: the caches must rebuild (options are inputs to the model).
                tree_bump(a);
            }),
    )
}

pub fn save_tree_options_pub(s: &mut App) {
    let _ = tree::write_options(s.engine.config_dir(), &s.tree_options);
}

/// The Project-view tree (g04-107): role=tree aria-label "Project"; rows role=treeitem with
/// expanded/selected state. The reference virtualises (overscan 12, Tree.tsx:336) — this shell
/// paints the flattened list (performance NOTE in coverage; `--tree` evidence needs every row).
pub fn tree_body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    // Rows come from the poll-maintained caches when fresh (no engine reads in the paint path,
    // rune AGENTS); before the first poll they are computed here from the loaded listings only.
    let rows = if s.tree_built_for == s.tree_rev { s.tree_rows_cache.clone() } else { tree_visible_nodes(s) };
    let decos: Vec<(String, tree::Deco)> = if s.tree_built_for == s.tree_rev {
        s.tree_deco_cache.iter().map(|(k, d)| (k.clone(), d.clone())).collect()
    } else {
        crate::app::tree_decorations(s).entries_ref().map(|(p, d)| (p.clone(), d.clone())).collect()
    };
    let deco_of = |path: &str| {
        decos.iter().find(|(p, _)| p == path).map(|(_, d)| d.clone()).or_else(|| {
            // Fall back to the live index only while the cache is cold (pre-first-poll paint).
            (s.tree_built_for != s.tree_rev).then(|| crate::app::tree_decorations(s).get(path)).flatten()
        })
    };
    let cut: Vec<String> = s.tree_cut_cache.clone();
    let mut el = col()
        .key("project-tree")
        .role("tree")
        .label("Project")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(0.0)
        .tab_index(0)
        // rune needs focusable(true) for keyboard focus (tab_index is order only); the reference
        // tree container is tabIndex=0 and owns the keys (Tree.tsx:725, g04-97..104).
        .focusable(true)
        .scroll(ScrollSpec::default())
        .on_key(|a: &mut App, ev: &KeyEvent, tx: &mut rune::Tx| tree_key_event(a, ev, tx))
        // Hotfix-19 #7 (STATE row #7): mirror `.tree:focus-within` (Tree.module.css:76-78) —
        // the selection rides the ACTIVE blue only while focus is on/inside the tree.
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.tree_focus_within = within;
        })
        // g04-98: right-click on the empty tree area selects the first root and opens its menu
        // (ProjectView.tsx:533-538).
        .on_secondary_press(|a: &mut App, _p, _tx: &mut rune::Tx| {
            let (rows, _) = tree_visible(a);
            if let Some(root) = rows.first() {
                a.selected = vec![root.key.clone()];
                a.lead = Some(root.key.clone());
                a.tree_menu_row = 0;
                a.tree_menu.open();
            }
        });
    if rows.is_empty() {
        // "Nothing to show in {ViewModeLabel}" (ProjectView.tsx:791-795, g04-40).
        let mode = tree::VIEW_MODES.iter().find(|(id, _)| *id == s.tree_mode).map(|(_, l)| *l).unwrap_or("Project");
        el = el.child(
            text(format!("Nothing to show in {mode}"))
                .key("project-tree-empty")
                .font(k.ty.ui)
                .color(t.fg_subtle)
                .pl(12.0)
                .pt(8.0),
        );
    }
    for (i, (n, depth)) in rows.iter().enumerate() {
        let selected = s.selected.iter().any(|k2| *k2 == n.key);
        let expanded = s.expanded.iter().any(|e| *e == n.key);
        let deco = deco_of(&n.path);
        let is_cut = cut.iter().any(|p| p == &n.path);
        let faded = n.ignored || deco.as_ref().is_some_and(|d| d.faded);
        let cut_alpha = if is_cut { tree::metrics::CUT_OPACITY } else { 1.0 };
        // VCS label colour (g04-32; tokens.css --vcs-* per kind, features/vcs/model.ts:27-35).
        let label_color = match deco.as_ref().map(|d| d.kind) {
            Some(tree::VcsKind::Modified) | Some(tree::VcsKind::Renamed) => t.vcs_modified,
            Some(tree::VcsKind::Added) => t.vcs_added,
            Some(tree::VcsKind::Deleted) => t.vcs_deleted,
            Some(tree::VcsKind::Untracked) => t.vcs_untracked,
            Some(tree::VcsKind::Ignored) => t.vcs_ignored,
            Some(tree::VcsKind::Conflicted) => t.vcs_conflict,
            None if faded => t.vcs_ignored,
            None => t.fg_strong,
        };
        let icon_name = tree::node_icon_name(n, None);
        let icon: &'static Icon = fileicons::by_name().get(icon_name).copied().unwrap_or(&fileicons::FT_FILE);
        let tooltip = deco.as_ref().map(|d| d.tooltip.clone()).unwrap_or_default();
        // Chevron column: 16px, --fg-muted, right/down; empty for leaves (g04-27).
        let chevron = if n.dir && n.placeholder.is_none() {
            glyph(if expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, 16.0).color(t.fg_muted)
        } else {
            row().key(format!("tree-chevron-pad-{i}")).w(tree::metrics::CHEVRON_W).h(tree::metrics::ROW_H).shrink()
        };
        let indent = tree::row_indent(*depth, s.settings.appearance.small_tree_indents);
        // Detail: the root shows tildify(path) (g04-34, ProjectView.tsx:762,1143).
        let detail = n.detail.clone().or_else(|| n.root.then(|| model::tildify(&n.path, s.home.as_deref())));
        let mut content = row()
            .key(format!("tree-row-{i}"))
            .role("treeitem")
            .label(if tooltip.is_empty() { n.label.clone() } else { format!("{} \u{2014} {tooltip}", n.label) })
            .help(if tooltip.is_empty() { n.path.clone() } else { tooltip.clone() })
            .expanded(n.dir && expanded)
            .a11y_selected(selected)
            .w_full()
            .h(tree::metrics::ROW_H)
            .shrink()
            .items_center()
            .gap(tree::metrics::ROW_GAP)
            .pl(indent)
            .pr(tree::metrics::ROW_PAD_R)
            .radius(tree::metrics::ROW_RADIUS)
            // Selection: --bg-tree-selected #2a4371 (g04-36, Tree.module.css .selected).
            // Ignored/excluded rows carry the 14% --vcs-ignored wash (excludedRow,
            // ProjectView.module.css:59-61, g04-33).
            .fill(if selected {
                // Hotfix-19 #7 (STATE row #7): Tree.module.css:72-78 — an unfocused tree shows
                // --bg-tree-selected-inactive; the active blue returns under `.tree:focus-within`
                // (tracked in s.tree_focus_within). Pre-fix the tree was always-active.
                if s.tree_focus_within {
                    t.bg_tree_selected
                } else {
                    t.bg_tree_selected_inactive
                }
            } else if faded || n.excluded {
                t.vcs_ignored.alpha(tree::metrics::EXCLUDED_MIX)
            } else {
                rune::Color::TRANSPARENT
            })
            .hover(t.bg_tree_hover)
            .child(chevron)
            .child(
                row()
                    .key(format!("tree-icon-{i}"))
                    .w(tree::metrics::ICON)
                    .h(tree::metrics::ICON)
                    .shrink()
                    // Hotfix-14 AUDIT #13: `.icon { margin-right: 2px }` (Tree.module.css:121-125)
                    // — with the row gap 4 the icon→label distance is the reference's 6px.
                    .mr(tree::metrics::ICON_MR)
                    .center()
                    // Excluded folders dim their icon only (dimIcon, ProjectView.tsx:296,312).
                    .child(glyph(icon, 16.0).color(if n.excluded { t.fg_muted.alpha(0.55) } else { t.fg_muted })),
            );
        if n.placeholder.is_some() {
            content = content.child(tree_inline_editor(s, k, i));
        } else {
            content = content.child(
                text(n.label.clone())
                    .key(format!("tree-label-{i}"))
                    // The root label is bold 600 (g04-31, ProjectView.module.css .rootLabel).
                    .font(if n.root { k.ty.ui_medium } else { k.ty.ui })
                    // Cut items render at 0.45 opacity (g04-36, .cut).
                    .color(label_color.alpha(cut_alpha))
                    .truncate()
                    .label(n.label.clone()),
            );
            if let Some(d) = detail {
                content = content.child(
                    text(d.clone())
                        .key(format!("tree-detail-{i}"))
                        .font(k.ty.small)
                        .color(t.fg_subtle)
                        .truncate()
                        .label(d),
                );
            }
        }
        let key = n.key.clone();
        let path = n.path.clone();
        let dir = n.dir;
        let ph = n.placeholder;
        let key_press = key.clone();
        let key2 = key.clone();
        let path_press = path.clone();
        content = content
            .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                if ph.is_some() {
                    return;
                }
                // Hotfix-19 #7: a pointer press focuses the TREE host (rows aren't focusable,
                // so tx.focus takes the first focusable element with that key — the host),
                // flipping the selection to the active lane like a real click (Tree.tsx:580s
                // container-owned focus; hf16 #6's proven pattern).
                tx.focus("project-tree", false);
                tree_select(a, &key_press, false);
                // Click semantics (g04-106, ProjectView.tsx:555-568): folders toggle only with
                // singleClickExpand; files open on single click only with singleClickOpen or
                // previewTab.
                let opts = a.tree_options.clone();
                if dir && opts.single_click_expand {
                    tree_toggle(a, &key_press);
                } else if !dir && (opts.single_click_open || opts.preview_tab) {
                    open_file_in_tree(a, &path_press);
                }
            })
            .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
                if ph.is_some() {
                    return;
                }
                tree_activate(a, &key2);
            })
            .on_secondary_press(move |a: &mut App, _p, _tx| {
                // Right mouse-down selects the row first when it is not already selected
                // (Tree.tsx:580-583, g04-98); a placeholder never opens a menu (L540).
                if ph.is_some() {
                    return;
                }
                if !a.selected.iter().any(|k2| *k2 == key) {
                    tree_select(a, &key, false);
                }
                a.tree_menu_row = i;
                a.tree_menu.open();
            });
        // The row context menu (g04-42..93): exactly one row owns the shared MenuState.
        if s.tree_menu.is_open() && s.tree_menu_row == i {
            content = tree_context_menu(s, k, layer, content);
        }
        el = el.child(content);
    }
    // Loading rows for pending folders (Tree.tsx:669-679, g04-37): loads run inline so this is
    // transient — kept for field-set parity.
    let pending: Vec<String> =
        if s.tree_built_for == s.tree_rev { s.tree_pending_cache.clone() } else { tree_pending(s) };
    for (j, dir) in pending.iter().enumerate() {
        el = el.child(
            row()
                .key(format!("tree-loading-{j}"))
                .role("presentation")
                .label("Loading\u{2026}")
                .h(tree::metrics::ROW_H)
                .w_full()
                .items_center()
                .gap(tree::metrics::ROW_GAP)
                .pl(tree::row_indent(
                    tree::relative_to(&s.root_path, dir).split('/').count() + 1,
                    s.settings.appearance.small_tree_indents,
                ))
                .child(text("Loading\u{2026}".to_string()).font(k.ty.small).color(t.fg_faint).label("Loading\u{2026}")),
        );
    }
    el
}

/// The flattened visible nodes WITH their tree depth (row indent, g04-28): depth counts rows,
/// not path segments, so a compacted chain keeps one level (model children, not paths).
pub fn tree_visible_nodes(s: &App) -> Vec<(tree::Node, usize)> {
    let model = tree_build(s);
    let (keys, _) = tree::visible_rows(&model, &s.expanded);
    let mut out: Vec<(tree::Node, usize)> = Vec::new();
    let mut depth_of: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for key in keys {
        let Some(n) = model.by_key.get(&key) else { continue };
        let depth = match model.children.iter().find(|(_, kids)| kids.iter().any(|k| k.key == key)) {
            Some((p, _)) => depth_of.get(p).copied().map(|d| d + 1).unwrap_or(0),
            None => 0,
        };
        depth_of.insert(key.clone(), depth);
        out.push((n.clone(), depth));
    }
    out
}

/// Expanded folders whose listing has not loaded (Tree.tsx:669-679 loading rows).
pub fn tree_pending(s: &App) -> Vec<String> {
    let model = tree_build(s);
    let (_, pending) = tree::visible_rows(&model, &s.expanded);
    pending
}

/// The inline editor on the placeholder row (g04-38: 18px input, 1px --accent border, aria
/// "New file name"/"New folder name"; Enter commits, Escape cancels; the error popup is the
/// role=alert line, ProjectView.tsx:225-240).
fn tree_inline_editor(s: &App, k: &Kit, i: usize) -> El {
    let t = theme::tokens();
    let Some(e) = s.editing.as_ref().filter(|e| e.kind == EditingKind::New) else {
        return row().key(format!("tree-inline-empty-{i}"));
    };
    let aria = if e.node_kind == tree::NewKind::Dir { "New folder name" } else { "New file name" };
    let error = e.error.clone();
    let field = TextInput::new(&e.edit)
        .label(aria.to_string())
        .placeholder(aria.to_string())
        .plain()
        .width(None)
        .autofocus()
        .on_edit(|a: &mut App| match &mut a.editing {
            Some(ed) => &mut ed.edit,
            None => &mut a.search,
        })
        .on_submit(|a: &mut App, _tx| {
            crate::app::tree_commit_new(a);
        })
        .build(k)
        // W4 fix (W3 leftover ①): the key used to carry the ROW index, so any rebuild that moved
        // the placeholder row (a re-render after the popup closed) re-created the field under a
        // new key and focus jumped back. One inline editor exists at a time, so the key is stable
        // and `tree_begin_new` focuses it explicitly with `Tx::focus_when_shown`.
        .key("tree-inline-input")
        .h(tree::metrics::INPUT_H);
    let mut out = row().key("tree-inline").gap(6.0).items_center().shrink().min_w(tree::metrics::INPUT_MIN_W).child(
        // Stable wrapper key too: the placeholder ROW index moves while the name is typed
        // (rows re-sort), and a re-keyed element re-mounts the field -> focus dies again.
        row()
            .key("tree-inline-box")
            .border_sides([1.0, 1.0, 1.0, 1.0], if error.is_some() { t.danger } else { t.accent })
            .radius(tree::metrics::INPUT_RADIUS)
            .child(field),
    );
    if let Some(err) = error {
        out = out.child(
            text(err.clone())
                .key(format!("tree-inline-error-{i}"))
                .role("alert")
                .font(k.ty.small)
                .color(t.danger)
                .label(err),
        );
    }
    out
}

/// Hotfix-19 #5 (STATE row #5): rewrites a `Vec<MenuEntry>` so every enabled `Item` row carries
/// the shell's pointer-armed selection: `.selected(armed == index)` (App.menu_armed = the last
/// surface+row the pointer entered) plus an `.on_hover` that writes/clears it. Rebuild-on-hover
/// is the standard shell reactive lane (the overlay surface rebuilds every frame it is open).
/// `Label`/`Separator`/`Custom` rows are non-selectable by spec; disabled/aria-disabled rows
/// never fire on_hover in the kit (item.rs:396 doc) — matches the reference's non-selectable
/// rows. GAP (declared): the kit's KEYBOARD roving index is runtime-internal (MenuState exposes
/// phase + submenu path only, state.rs:56-90; the roving highlight rides `focus_highlight`
/// grey, item/render.rs:196-199) — keyboard-armed rows therefore stay kit-grey, pointer-only
/// arming here.
pub fn arm_entries_vec(s: &App, host: &str, entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let armed = s.menu_armed.as_ref().filter(|(h, _)| &**h == host).map(|(_, i)| *i);
    entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| match e {
            MenuEntry::Item(item) => {
                let hw: std::rc::Rc<str> = host.into();
                let hc = hw.clone();
                MenuEntry::item(
                    // Picking a row ends the arming (the reference clears roving on select).
                    item.selected(armed == Some(i))
                        .on_hover(move |a: &mut App, inside: bool, _tx: &mut rune::Tx| {
                            if inside {
                                a.menu_armed = Some((hw.clone(), i));
                            } else if a.menu_armed.as_ref().is_some_and(|(h2, i2)| &**h2 == &*hc && *i2 == i) {
                                a.menu_armed = None;
                            }
                        })
                        .on_select_tx(|a: &mut App, _tx: &mut rune::Tx| a.menu_armed = None),
                )
            }
            other => other,
        })
        .collect()
}

/// Hotfix-20 #5 tail: a chain step as `.item()`-built menu surfaces are transcribed to a Vec
/// (Row = the old `.item(MenuItem…)`, Sep = `.separator()`, SepKey = `.separator_keyed(k)`).
pub enum ArmEntry {
    Row(MenuItem),
    /// Plain separator — the kit keys it by position (`sep{index}`), like `Menu::separator`.
    Sep,
    /// Separator that had its own key (`Menu::separator_keyed`); owned because some surfaces
    /// key theirs per-row (`format!("recent-menu-{i}-sep-1")`).
    SepKey(String),
}

/// Hotfix-20 #5 tail: [`arm_menu`] for surfaces built as `.item()`/`.separator*()` CHAINS
/// (the gap HANDOFF-h19 declares: those surfaces rode the kit default selected fill and never
/// got the pointer-armed blue). Transcribe the chain IN ORDER to `Vec<ArmEntry>` — every step
/// (separators included) keeps the position it had in the chain, so the ARMED lane runs through
/// [`arm_entries_vec`] (the single shared rewriter — no second implementation here) and the
/// kit's position-keyed separators (`sep{index}`, mod.rs:187-194) plus explicit `SepKey` slots
/// stay byte-identical to the old chain.
pub fn arm_menu_keyed(s: &App, host: &str, menu: Menu, entries: Vec<ArmEntry>) -> Menu {
    let t = theme::tokens();
    let mut menu = menu.selected_fill(t.bg_tree_selected).on_close_tx(|a: &mut App, _tx: &mut rune::Tx| {
        a.menu_armed = None;
    });
    let sep_keys: Vec<Option<String>> = entries
        .iter()
        .map(|e| match e {
            ArmEntry::SepKey(k) => Some(k.clone()),
            _ => None,
        })
        .collect();
    let armed_all = arm_entries_vec(s, host, entries.into_iter().map(ArmEntry::into_entry).collect());
    for (i, e) in armed_all.into_iter().enumerate() {
        menu = match e {
            MenuEntry::Item(item) => menu.item(*item),
            MenuEntry::Separator => match &sep_keys[i] {
                Some(key) => menu.separator_keyed(key.clone()),
                None => menu.separator(),
            },
            MenuEntry::Label(text) => menu.item(MenuItem::new(text).aria_disabled(true)),
            MenuEntry::Custom(el) => menu.custom(el),
        };
    }
    menu
}

impl ArmEntry {
    fn into_entry(self) -> MenuEntry {
        match self {
            ArmEntry::Row(item) => MenuEntry::item(item),
            ArmEntry::Sep | ArmEntry::SepKey(_) => MenuEntry::Separator,
        }
    }
}

/// [`arm_entries_vec`] folded into the kit builder PLUS the spec pin `Menu::selected_fill =
/// --bg-tree-selected` on the surface (kit render.rs:103 conflates the selected fill with
/// `c.pressed` unless pinned; the pin propagates to child submenu surfaces — the kit builds
/// them with the parent's `look`, item/render.rs:985). One call replaces `push_entries` at
/// every entry-Vec menu site.
pub fn arm_menu(s: &App, host: &str, menu: Menu, entries: Vec<MenuEntry>) -> Menu {
    let t = theme::tokens();
    let mut menu = menu.selected_fill(t.bg_tree_selected).on_close_tx(|a: &mut App, _tx: &mut rune::Tx| {
        a.menu_armed = None;
    });
    for e in arm_entries_vec(s, host, entries) {
        menu = match e {
            MenuEntry::Item(item) => menu.item(*item),
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Label(text) => menu.item(MenuItem::new(text).aria_disabled(true)),
            MenuEntry::Custom(el) => menu.custom(el),
        };
    }
    menu
}

/// The Project-view popup menu (g04-42..93): contextMenu.ts items verbatim, every row wired to
fn tree_context_menu(s: &App, k: &Kit, layer: &mut Vec<El>, trigger: El) -> El {
    let entries = tree_context_entries(s);
    let menu = Menu::new("tree-context-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
        .label("Project")
        .trigger(trigger)
        // Bound to the MenuState the rows set on right-click: the kit then tracks submenu open
        // state (submenu_entries needs an open_state to auto-open, overlays/menu/state.rs:211)
        // and closes the menu on Escape / pick, returning focus to the trigger.
        .open_state(&s.tree_menu, |a: &mut App| &mut a.tree_menu)
        .placement(Placement::BottomStart)
        .min_width(300.0);
    arm_menu(s, "tree-context-menu", menu, entries).build(k, layer)
}

/// A context row dispatching a registry id (the reference resolves { kind: "action" } through
/// the Menu, Menu.tsx:80-93; here the same ids flow through `dispatch`).
fn ctx_item(id: &'static str, label: &str, key: &str, icon: Option<&'static Icon>, sc: Option<&str>) -> MenuItem {
    let mut item = MenuItem::new(label.to_string()).key(format!("tree-menu-{key}")).help(id.to_string()).on_select_tx(
        move |a: &mut App, tx: &mut rune::Tx| {
            a.tree_menu.close();
            crate::app::dispatch(a, id, tx);
        },
    );
    if let Some(i) = icon {
        item = item.icon(i);
    }
    if let Some(sc) = sc {
        item = item.shortcut(sc.to_string());
    }
    item
}

fn ctx_entry(id: &'static str, label: &str, key: &str, icon: Option<&'static Icon>, sc: Option<&str>) -> MenuEntry {
    MenuEntry::item(ctx_item(id, label, key, icon, sc))
}

/// Every g04 context-menu item (contextMenu.ts:141-421), with the reference's hide/disable
/// rules recomputed from the selection.
pub fn tree_context_entries(s: &App) -> Vec<MenuEntry> {
    let nodes = tree_selected_nodes(s);
    let lead = nodes.first().cloned();
    let single = if nodes.len() == 1 { lead.clone() } else { None };
    let non_root: Vec<&tree::Node> = nodes.iter().filter(|n| !n.root).collect();
    let files: Vec<&tree::Node> = nodes.iter().filter(|n| !n.dir).collect();
    let single_file = single.as_ref().filter(|n| !n.dir).cloned();
    let folder = lead.as_ref().map(|n| if n.dir { n.path.clone() } else { tree::parent_of(&n.path) });
    // The same rule table the unit tests pin (context_ids below): single source of truth for
    // which rows appear, mirroring contextMenu.ts's locals.
    let flags = CtxFlags::from_nodes(&nodes, &s.root_path, s.engine.is_git(), s.file_clipboard.is_some());
    let in_project = flags.in_project;
    let is_git = s.engine.is_git();
    let mut items: Vec<MenuEntry> = Vec::new();
    // g04-42 "Remove from Workspace": only when the single selection is a workspace member root
    // (contextMenu.ts:155-157). The shell opens single projects (no workspace contributions), so
    // the row is absent exactly like the reference for this build.
    // g04-43..45 New ▸ File / Directory (newMenuItems, contextMenu.ts:54-94; the JVM/Python
    // Package arms need the Project Structure source-root model — no java/kotlin roots exist in
    // GitRune's spec surface here, so "Directory" renders, g04-45's plain-project arm).
    items.push(MenuEntry::item(MenuItem::new("New").key("tree-menu-new").icon(&icons::PLUS).submenu_entries(vec![
        ctx_entry("project.newFile", "File", "new-file", Some(&fileicons::FT_FILE), Some("Alt+Insert")),
        ctx_entry("project.newFolder", "Directory", "new-dir", Some(&fileicons::FOLDER), None),
    ])));
    items.push(MenuEntry::Separator);
    // g04-46/47 Cut / Copy (disabled when the selection holds only roots, L168/176).
    items.push(MenuEntry::item(
        ctx_item("project.cut", "Cut", "cut", Some(&icons::CUT), model::shortcut_label("project.cut"))
            .aria_disabled(non_root.is_empty()),
    ));
    items.push(MenuEntry::item(
        ctx_item("project.copy", "Copy", "copy", Some(&icons::COPY), model::shortcut_label("project.copy"))
            .aria_disabled(non_root.is_empty()),
    ));
    // g04-48 Copy Path/Reference ▸ Absolute Path / File Name / Path From Content Root.
    let lead_path = lead.as_ref().map(|n| n.path.clone()).unwrap_or_default();
    let lead_name = lead.as_ref().map(|n| tree::name_of(&n.path).to_string()).unwrap_or_default();
    let lead_rel = lead.as_ref().map(|n| tree::relative_to(&s.root_path, &n.path)).unwrap_or_default();
    items.push(MenuEntry::item(
        MenuItem::new("Copy Path/Reference\u{2026}").key("tree-menu-copy-path").submenu_entries(vec![
            MenuEntry::item(
                MenuItem::new("Absolute Path")
                    .key("tree-menu-copy-abs")
                    .shortcut(model::shortcut_label("project.copyAbsolutePath").unwrap_or("Ctrl+Shift+C").to_string())
                    .on_select_tx(move |a: &mut App, tx| {
                        a.tree_menu.close();
                        tx.copy(lead_path.clone());
                        // operations.ts:839-846 copyPaths -> `editor.showHint` (the transient status
                        // line), NOT a balloon; the shell routes it to workbench.info (deviation D-6).
                        crate::app::show_status_info(a, &format!("Copied {lead_path}"));
                    }),
            ),
            MenuEntry::item(MenuItem::new("File Name").key("tree-menu-copy-name").on_select_tx(
                move |a: &mut App, tx| {
                    a.tree_menu.close();
                    tx.copy(lead_name.clone());
                    crate::app::show_status_info(a, &format!("Copied {lead_name}"));
                },
            )),
            MenuEntry::item(MenuItem::new("Path From Content Root").key("tree-menu-copy-rel").on_select_tx(
                move |a: &mut App, tx| {
                    a.tree_menu.close();
                    tx.copy(lead_rel.clone());
                    crate::app::show_status_info(a, &format!("Copied {lead_rel}"));
                },
            )),
        ]),
    ));
    // g04-49 Paste: disabled while the clipboard is empty (canPaste, operations.ts:622-624).
    let can_paste = s.file_clipboard.is_some();
    items.push(MenuEntry::item(
        ctx_item("project.paste", "Paste", "paste", Some(&icons::PASTE), model::shortcut_label("project.paste"))
            .aria_disabled(!can_paste),
    ));
    items.push(MenuEntry::Separator);
    // g04-50 Jump to Source: shown when the selection includes files (L206).
    if !files.is_empty() {
        items.push(ctx_entry(
            "project.open",
            "Jump to Source",
            "jump",
            Some(&icons::EDIT),
            model::shortcut_label("project.open"),
        ));
    }
    // g04-51 Find Usages: single non-dir inside the project (inProject && singleFile, L213).
    // The reference stubs usage search to [] (operations.ts:17-22): "No usages of '<name>'
    // found" is the shipped product's honest answer.
    if in_project && single_file.is_some() {
        let name = single_file.as_ref().map(|n| tree::name_of(&n.path).to_string()).unwrap_or_default();
        items.push(MenuEntry::item(
            MenuItem::new("Find Usages")
                .key("tree-menu-usages")
                .help("project.findUsages")
                .shortcut(model::shortcut_label("project.findUsages").unwrap_or("Alt+F7").to_string())
                .on_select(move |a: &mut App| {
                    a.tree_menu.close();
                    notify(a, &format!("No usages of \u{2018}{name}\u{2019} found"));
                }),
        ));
    }
    // g04-52/53 Find in Files… / Replace in Files…: `delegated()` HIDES them when the action is
    // unregistered (contextMenu.ts:116-124) and find.* registers nothing in GitRune (g04 note) —
    // so the reference shows neither row. The shell keeps both VISIBLE as disabled rows carrying
    // the reference labels + the reason (three-question table, coverage): the task requires the
    // items and the user must see why they do nothing.
    if folder.is_some() {
        items.push(MenuEntry::item(
            MenuItem::new("Find in Files\u{2026}")
                .key("tree-menu-find")
                .icon(&icons::SEARCH)
                .aria_disabled(true)
                .shortcut("Ctrl+Shift+F")
                .help("find.inPath registers no action in GitRune (g04-52)")
                .on_select(|a: &mut App| notify(a, "Find in Files\u{2026} registers no action in GitRune (g04-52)")),
        ));
        items.push(MenuEntry::item(
            MenuItem::new("Replace in Files\u{2026}")
                .key("tree-menu-replace")
                .aria_disabled(true)
                .shortcut("Ctrl+Shift+R")
                .help("find.replaceInPath registers no action in GitRune (g04-53)")
                .on_select(|a: &mut App| notify(a, "Replace in Files\u{2026} registers no action in GitRune (g04-53)")),
        ));
    }
    items.push(MenuEntry::Separator);
    // g04-53..57 Refactor ▸: Rename… (single non-root, L228), Move… / Copy… with the reference's
    // dynamic labels (L235-246), separator, Safe Delete… (L247-253). An all-separator submenu
    // hides (L129-133) — the project root yields no Refactor row (contextMenu.test.ts:177-185).
    let mut refactor: Vec<MenuEntry> = Vec::new();
    if single.as_ref().is_some_and(|n| !n.root) {
        refactor.push(ctx_entry(
            "project.rename",
            "Rename\u{2026}",
            "rename",
            None,
            model::shortcut_label("project.rename"),
        ));
    }
    if !non_root.is_empty() {
        let move_label = if non_root.len() == 1 {
            if non_root[0].dir { "Move Directory\u{2026}" } else { "Move File\u{2026}" }
        } else {
            "Move\u{2026}"
        };
        let copy_label = if non_root.len() == 1 {
            if non_root[0].dir { "Copy Directory\u{2026}" } else { "Copy File\u{2026}" }
        } else {
            "Copy\u{2026}"
        };
        refactor.push(ctx_entry("project.move", move_label, "move", None, model::shortcut_label("project.move")));
        refactor.push(ctx_entry(
            "project.copyElement",
            copy_label,
            "copyel",
            None,
            model::shortcut_label("project.copyElement"),
        ));
        refactor.push(MenuEntry::Separator);
        refactor.push(ctx_entry("project.delete", "Safe Delete\u{2026}", "safedel", None, Some("Delete")));
    }
    if refactor.iter().any(|e| !matches!(e, MenuEntry::Separator)) {
        items.push(MenuEntry::item(MenuItem::new("Refactor").key("tree-menu-refactor").submenu_entries(refactor)));
        items.push(MenuEntry::Separator);
    }
    // g04-58/59 Reformat Code / Optimize Imports: HIDDEN in the reference (code.reformatFile /
    // code.optimizeImportsFile are not registered — g04-58/59 notes cite contextMenu.ts:261,268).
    // Hidden per spec; registered in actions.rs only through the native menu spec.
    // g04-60 Delete…: always present, disabled for root-only selections (L274-280).
    items.push(MenuEntry::item(
        ctx_item(
            "project.delete",
            "Delete\u{2026}",
            "delete",
            Some(&icons::TRASH),
            model::shortcut_label("project.delete"),
        )
        .aria_disabled(non_root.is_empty())
        .danger(true),
    ));
    items.push(MenuEntry::Separator);
    // g04-61 Contributed projectView group (Run/Debug '…'): no contribution exists in GitRune
    // (g04-61) — absent exactly like the reference.
    // g04-62..65 Open In ▸: the reveal row (dynamic OS label, contextMenu.ts:460-465), Terminal
    // hidden (terminal.openAt unregistered, g04-64), contributed openIn group empty (g04-65).
    let reveal_label = if cfg!(windows) {
        "Explorer"
    } else if cfg!(target_os = "linux") {
        "Files"
    } else {
        "Finder"
    };
    items.push(MenuEntry::item(MenuItem::new("Open In").key("tree-menu-openin").submenu_entries(vec![
        MenuEntry::item(
            MenuItem::new(reveal_label.to_string()).key("tree-menu-reveal").icon(&icons::EXTERNAL_LINK).on_select_tx(
                |a: &mut App, tx| {
                    a.tree_menu.close();
                    tree_reveal_in_finder(a, tx);
                },
            ),
        ),
    ])));
    items.push(MenuEntry::Separator);
    // g04-66..68 Local History ▸ (single node only; hidden if both children are missing — both
    // ids exist): Show History (vcs.localHistory, history_list_dir/history_restore) +
    // Put Label… (history_put_label).
    if single.is_some() {
        let path = single.as_ref().map(|n| n.path.clone()).unwrap_or_default();
        let dir = single.as_ref().map(|n| n.dir).unwrap_or(false);
        let hist = vec![
            MenuEntry::item(
                MenuItem::new("Show History").key("tree-menu-localhistory").help("vcs.localHistory").on_select(
                    move |a: &mut App| {
                        a.tree_menu.close();
                        a.local_history = Some(path.clone());
                        // history_list_dir (commands/history.rs:14): snapshots, newest first.
                        a.local_history_rows = list_local_history(a, &path, dir);
                    },
                ),
            ),
            ctx_entry("localHistory.putLabel", "Put Label\u{2026}", "putlabel", None, None),
        ];
        items.push(MenuEntry::item(MenuItem::new("Local History").key("tree-menu-history").submenu_entries(hist)));
    }
    // g04-69 Reload from Disk (project.reloadFromDisk, Ctrl+Alt+Y).
    items.push(ctx_entry(
        "project.reloadFromDisk",
        "Reload from Disk",
        "reload",
        Some(&icons::REFRESH),
        model::shortcut_label("project.reloadFromDisk"),
    ));
    items.push(MenuEntry::Separator);
    // g04-70..89 Git ▸ — only inside a git project (contextMenu.ts:318; hidden entirely when the
    // selection leaves the root — Scratches rule L150-151).
    if in_project && is_git {
        let dirs = nodes.iter().any(|n| n.dir);
        let commit_label = if dirs || nodes.len() > 1 { "Commit\u{2026}" } else { "Commit File\u{2026}" };
        // vcsArg (operations.ts:882-885): single path or the whole selection for Add/ignore.
        let arg_paths: Vec<std::path::PathBuf> =
            nodes.iter().filter(|n| !n.root).map(|n| std::path::PathBuf::from(&n.path)).collect();
        let arg_shared = std::rc::Rc::new(arg_paths);
        let mut git: Vec<MenuEntry> = Vec::new();
        git.push(ctx_entry("vcs.commit", commit_label, "git-commit", None, model::shortcut_label("vcs.commit")));
        let p0 = std::rc::Rc::clone(&arg_shared);
        git.push(MenuEntry::item(
            MenuItem::new("Add")
                .key("tree-menu-git-add")
                .help("vcs.addToVcs")
                .shortcut(model::shortcut_label("vcs.addToVcs").unwrap_or("Ctrl+Alt+A").to_string())
                .on_select_tx(move |a: &mut App, _tx| {
                    a.tree_menu.close();
                    stage_paths(a, (*p0).clone());
                }),
        ));
        // g04-73 Add to .gitignore ▸ (hidden when the selection contains the root, L328-330).
        if !nodes.is_empty() && non_root.len() == nodes.len() {
            let p1 = std::rc::Rc::clone(&arg_shared);
            let p2 = std::rc::Rc::clone(&arg_shared);
            git.push(MenuEntry::item(MenuItem::new("Add to .gitignore").key("tree-menu-gitignore").submenu_entries(
                vec![
                        MenuEntry::item(
                            MenuItem::new(".gitignore")
                                .key("tree-menu-ignore-shared")
                                .help("vcs.ignoreShared")
                                .on_select_tx(move |a: &mut App, _tx| {
                                    a.tree_menu.close();
                                    add_to_ignore(a, (*p1).clone(), ide_vcs::IgnoreDestination::Gitignore);
                                }),
                        ),
                        MenuEntry::item(
                            MenuItem::new(".git/info/exclude")
                                .key("tree-menu-ignore-local")
                                .help("vcs.ignoreLocal")
                                .on_select_tx(move |a: &mut App, _tx| {
                                    a.tree_menu.close();
                                    add_to_ignore(a, (*p2).clone(), ide_vcs::IgnoreDestination::LocalExclude);
                                }),
                        ),
                    ],
            )));
        }
        git.push(MenuEntry::Separator);
        // g04-74 Annotate (single file only, L336; unbound [] per keymaps → no shortcut text).
        if single_file.is_some() {
            git.push(ctx_entry("vcs.annotate", "Annotate with Git Blame", "git-annotate", None, None));
        }
        git.push(ctx_entry("vcs.showDiff", "Show Diff", "git-diff", None, model::shortcut_label("vcs.showDiff")));
        // g04-76/77 Compare with Branch… / Show History: hidden for placeholder rows (L338-341)
        // — placeholders never reach the menu; rows render.
        git.push(ctx_entry("vcs.compareWithBranch", "Compare with Branch\u{2026}", "git-branch-cmp", None, None));
        git.push(ctx_entry("vcs.showHistory", "Show History", "git-history", None, None));
        git.push(ctx_entry(
            "vcs.rollback",
            "Rollback\u{2026}",
            "git-rollback",
            None,
            model::shortcut_label("vcs.rollback"),
        ));
        git.push(MenuEntry::Separator);
        git.push(ctx_entry("vcs.push", "Push\u{2026}", "git-push", None, model::shortcut_label("vcs.push")));
        git.push(ctx_entry("vcs.update", "Pull\u{2026}", "git-pull", None, model::shortcut_label("vcs.update")));
        git.push(ctx_entry("vcs.fetch", "Fetch", "git-fetch", None, None));
        git.push(ctx_entry("vcs.merge", "Merge\u{2026}", "git-merge", None, None));
        git.push(ctx_entry("vcs.rebase", "Rebase\u{2026}", "git-rebase", None, None));
        git.push(MenuEntry::Separator);
        git.push(ctx_entry(
            "vcs.branches",
            "Branches\u{2026}",
            "git-branches",
            None,
            model::shortcut_label("vcs.branches"),
        ));
        git.push(ctx_entry(
            "vcs.newBranch",
            "New Branch\u{2026}",
            "git-newbranch",
            None,
            model::shortcut_label("vcs.newBranch"),
        ));
        git.push(ctx_entry("vcs.newTag", "New Tag\u{2026}", "git-newtag", None, None));
        git.push(ctx_entry("vcs.resetHead", "Reset HEAD\u{2026}", "git-resethead", None, None));
        git.push(MenuEntry::Separator);
        git.push(ctx_entry("vcs.stash", "Stash Changes\u{2026}", "git-stash", None, None));
        git.push(ctx_entry("vcs.unstash", "Unstash Changes\u{2026}", "git-unstash", None, None));
        items
            .push(MenuEntry::item(MenuItem::new("Git").key("tree-menu-git").icon(&icons::BRANCH).submenu_entries(git)));
        items.push(MenuEntry::Separator);
    }
    // g04-90..92 Compare selections: exactly 2 dirs / exactly 2 files, else the single-node
    // "Compare With…" arm (contextMenu.ts:364-390; mixed selections hide all compare rows —
    // contextMenu.test.ts:82-83).
    let two_dirs = nodes.len() == 2 && nodes.iter().all(|n| n.dir);
    let two_files = nodes.len() == 2 && files.len() == 2;
    if two_dirs {
        items.push(ctx_entry("diff.compareDirectories", "Compare Directories", "cmp-dirs", Some(&icons::DIFF), None));
    }
    if two_files {
        items.push(ctx_entry("diff.compareFiles", "Compare Files", "cmp-files", Some(&icons::DIFF), None));
    } else if single.is_some() {
        items.push(ctx_entry(
            "diff.compareWith",
            "Compare With\u{2026}",
            "cmp-with",
            Some(&icons::DIFF),
            model::shortcut_label("project.compareWith"),
        ));
    }
    // g04-93 Mark Directory as ▸: inside project, single non-root dir (L392); the current role
    // is filtered out (L405-407); Unmark / "Cancel Exclusion" row when one is set (L408-417).
    if in_project && single.as_ref().is_some_and(|n| n.dir && !n.root) {
        let rel = single.as_ref().map(|n| tree::relative_to(&s.root_path, &n.path)).unwrap_or_default();
        let current = directory_role(s, &rel);
        let mut mark: Vec<MenuEntry> = Vec::new();
        for (role, label, icon) in [
            ("source", "Sources Root", &fileicons::FOLDER_SOURCE),
            ("test", "Test Sources Root", &fileicons::FOLDER_TEST),
            ("resources", "Resources Root", &fileicons::FOLDER_RESOURCES),
            ("excluded", "Excluded", &fileicons::FOLDER_EXCLUDED),
        ] {
            if current.as_deref() == Some(role) {
                continue;
            }
            let rel2 = rel.clone();
            let r = role.to_string();
            mark.push(MenuEntry::item(
                MenuItem::new(label.to_string())
                    .key(format!("tree-menu-mark-{role}"))
                    .icon(icon)
                    .help(format!("markDirectory: {role}"))
                    .on_select(move |a: &mut App| {
                        a.tree_menu.close();
                        mark_directory(a, &rel2, Some(&r));
                    }),
            ));
        }
        if let Some(cur) = current.clone() {
            let rel2 = rel.clone();
            mark.push(MenuEntry::item(
                MenuItem::new(if cur == "excluded" {
                    "Cancel Exclusion".to_string()
                } else {
                    format!("Unmark as {}", role_label(&cur))
                })
                .key("tree-menu-mark-unmark")
                .on_select(move |a: &mut App| {
                    a.tree_menu.close();
                    mark_directory(a, &rel2, None);
                }),
            ));
        }
        items.push(MenuEntry::item(MenuItem::new("Mark Directory as").key("tree-menu-mark").submenu_entries(mark)));
    }
    items
}

/// "Reveal in Explorer" (g04-63; fileManager.ts:34-39 revealItemInDir): rune's `Tx::reveal_path`
/// is the direct equivalent (W1's welcome menu already uses it).
pub fn tree_reveal_in_finder(s: &App, tx: &mut rune::Tx) {
    let nodes = tree_selected_nodes(s);
    if let Some(n) = nodes.first() {
        let _ = tx.reveal_path(std::path::PathBuf::from(&n.path));
    }
}

/// g04-93 markDirectory.ts:24-37 — the role lists live under `projectStructure.*` in the
/// settings (the reference writes the PROJECT-scope file `<project>/.gitrune/settings.toml`; the
/// shell's rule "only modify apps/desktop" forbids writing into the repo, so it persists the
/// same keys in its own recents-dir settings.toml — declared deviation, NOTE in coverage).
fn directory_role(s: &App, rel: &str) -> Option<String> {
    let st = &s.settings.project_structure;
    let has = |list: &[String]| list.iter().any(|p| p == rel);
    if has(&st.source_roots) {
        Some("source".into())
    } else if has(&st.test_roots) {
        Some("test".into())
    } else if has(&st.resource_roots) {
        Some("resources".into())
    } else if has(&st.excluded) {
        Some("excluded".into())
    } else {
        None
    }
}

fn role_label(role: &str) -> &'static str {
    match role {
        "source" => "Sources Root",
        "test" => "Test Sources Root",
        "resources" => "Resources Root",
        "excluded" => "Excluded",
        _ => "Root",
    }
}

fn mark_directory(s: &mut App, rel: &str, role: Option<&str>) {
    let list_key = match role {
        Some("source") => "projectStructure.sourceRoots",
        Some("test") => "projectStructure.testRoots",
        Some("resources") => "projectStructure.resourceRoots",
        Some("excluded") => "projectStructure.excluded",
        _ => "",
    };
    if list_key.is_empty() {
        // Unmark: drop from every role list (markDirectory.ts writes null).
        for key in [
            "projectStructure.sourceRoots",
            "projectStructure.testRoots",
            "projectStructure.resourceRoots",
            "projectStructure.excluded",
        ] {
            let cur = setting_strings(s, key);
            let next: Vec<String> = cur.into_iter().filter(|p| p != rel).collect();
            crate::app::set_setting(s, key, serde_json::json!(next));
        }
        notify(s, &format!("Unmarked {rel}"));
        return;
    }
    let mut cur = setting_strings(s, list_key);
    if !cur.iter().any(|p| p == rel) {
        cur.push(rel.to_string());
    }
    crate::app::set_setting(s, list_key, serde_json::json!(cur));
    notify(s, &format!("Marked {rel} as {}", role_label(role.unwrap_or(""))));
}

fn setting_strings(s: &App, key: &str) -> Vec<String> {
    let v = serde_json::to_value(&s.settings).unwrap_or_default();
    let mut cur = &v;
    for seg in key.split('.') {
        cur = &cur[seg];
    }
    cur.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Local glyph helper kept here (identical to app.rs's private one) so this module stays
/// independent of app internals.
fn glyph(i: &'static Icon, size: f32) -> El {
    icon(i, size)
}

// ---------------------------------------------------------------------------
// W3: the tree keyboard router (ProjectView.tsx:701-747 onKeyDown + Tree.tsx
// 484-577), the New popup (NewPopup.tsx), the dialogs (Delete confirm / Rename /
// Put Label / Local History) and the project-view action execution.
// ---------------------------------------------------------------------------

/// Viewport height used for PageUp/PageDown (Tree.tsx:486 reads the scroll box; the left
/// panel body is ~600 px tall in the default 1440×900 window).
const TREE_VIEW_H: f32 = 600.0;

/// Every key the ProjectView handles itself (g04-97..107). While an editor/dialog owns focus
/// the field consumes typing, so those states bail out first (ProjectView.tsx:702,100).
pub fn tree_key_event(a: &mut App, ev: &KeyEvent, tx: &mut rune::Tx) -> bool {
    if a.editing.is_some() || a.delete_dialog.is_some() || a.put_label.is_some() {
        return false;
    }
    if a.new_popup {
        // The popup owns its keys (its field's on_key below); Escape closes it.
        if matches!(ev.key, Key::Escape) {
            a.new_popup = false;
            return true;
        }
        return false;
    }
    if a.local_history.is_some() {
        if matches!(ev.key, Key::Escape) {
            a.local_history = None;
            return true;
        }
        return false;
    }
    if a.tree_menu.is_open() || a.tree_options_menu.is_open() || a.tree_title_menu.is_open() {
        return false;
    }
    let m = ev.mods;
    let shift = m.shift;
    if ev.is_command('x') {
        tree_copy_selection(a, true, tx);
        return true;
    }
    if ev.is_command('c') && m.shift {
        // ⇧⌘C / Ctrl+Shift+C copy absolute path (ProjectView.tsx:728-730, g04-104).
        tree_copy_paths(a, "absolute", tx);
        return true;
    }
    if ev.is_command('c') {
        tree_copy_selection(a, false, tx);
        return true;
    }
    if ev.is_command('v') {
        tree_paste(a);
        return true;
    }
    if ev.is_command('a') {
        // Ctrl/⌘A selects all visible rows (Tree.tsx:567-571, g04-101).
        return tree_key(a, TreeCmd::SelectAll, false, TREE_VIEW_H);
    }
    if ev.is_command('z') {
        // ⌘Z/Ctrl+Z undoLastFileOperation: the last rename/move renames back (g04-104/127).
        if let Some((from, to)) = a.last_op.take() {
            if a.engine.fs_rename(std::path::Path::new(&to), std::path::Path::new(&from)).is_ok() {
                read_dir(a, &tree::parent_of(&from));
                read_dir(a, &tree::parent_of(&to));
                a.vcs_status = a.engine.vcs_status().unwrap_or_default();
                tree_reveal(a, &from);
            }
            return true;
        }
        notify(a, "Nothing to undo in the project view");
        return true;
    }
    // project.expandAll / collapseAll chords (intellij-windows.ts:220-221, g04-10/11).
    if m.cmd && matches!(&ev.key, Key::Text(t) if t == "=" || t == "+") {
        tree_expand_all(a);
        return true;
    }
    if m.cmd && matches!(&ev.key, Key::Text(t) if t == "-") {
        tree_collapse_all(a);
        return true;
    }
    match &ev.key {
        Key::Up => tree_key(a, TreeCmd::Up, shift, TREE_VIEW_H),
        Key::Down => tree_key(a, TreeCmd::Down, shift, TREE_VIEW_H),
        Key::Left => tree_key(a, TreeCmd::Left, shift, TREE_VIEW_H),
        Key::Right => tree_key(a, TreeCmd::Right, shift, TREE_VIEW_H),
        Key::Home => tree_key(a, TreeCmd::Home, shift, TREE_VIEW_H),
        Key::End => tree_key(a, TreeCmd::End, shift, TREE_VIEW_H),
        Key::PageUp => tree_key(a, TreeCmd::PageUp, shift, TREE_VIEW_H),
        Key::PageDown => tree_key(a, TreeCmd::PageDown, shift, TREE_VIEW_H),
        Key::Enter => tree_key(a, TreeCmd::Enter, shift, TREE_VIEW_H),
        Key::Function(4) => {
            // F4 Jump to Source (intellij-windows.ts:214, g04-100).
            if let Some(lead) = a.lead.clone() {
                tree_activate(a, &lead);
            }
            true
        }
        Key::Delete => {
            // Del deletes (ProjectView.tsx:706-709); Shift+Del cuts (project.cut,
            // intellij-windows.ts:211) — g04-103/106.
            if shift {
                tree_copy_selection(a, true, tx);
            } else {
                tree_begin_delete(a);
            }
            true
        }
        Key::Function(6) if shift => {
            // ⇧F6 rename (project.rename, intellij-windows.ts:206, g04-54/104).
            tree_begin_rename(a);
            true
        }
        Key::Function(6) => {
            // F6 Move… (project.move): the reference opens its Move dialog (target chooser);
            // the shell routes to the native folder picker, then fs_rename (fs.rs:68) — real.
            let Some(lead) = a.lead.clone() else { return true };
            let (rows, _) = tree_visible(a);
            let Some(node) = rows.iter().find(|n| n.key == lead).cloned() else { return true };
            if node.root {
                return true;
            }
            let path = node.path.clone();
            tx.open_folder(
                rune::FileDialogOptions { title: "Move".into(), directory: None, ..Default::default() },
                move |a: &mut App, dest, _tx| {
                    if let Ok(Some(dest)) = dest {
                        let dest = crate::app::display_path(&dest);
                        let to = tree::join_path(&dest, tree::name_of(&path));
                        if a.engine.fs_rename(std::path::Path::new(&path), std::path::Path::new(&to)).is_ok() {
                            a.last_op = Some((path.clone(), to.clone()));
                            read_dir(a, &tree::parent_of(&path));
                            read_dir(a, &dest);
                            a.vcs_status = a.engine.vcs_status().unwrap_or_default();
                            tree_reveal(a, &to);
                        }
                    }
                },
            );
            true
        }
        Key::Function(5) => {
            // F5 Copy… (project.copyElement, intellij-windows.ts:209): duplicate in place with
            // the reference's unique-name rule ("Foo copy.kt", paths.ts:57-64) via fs_copy.
            let Some(lead) = a.lead.clone() else { return true };
            let (rows, _) = tree_visible(a);
            let Some(node) = rows.iter().find(|n| n.key == lead).cloned() else { return true };
            if node.root {
                return true;
            }
            let parent = tree::parent_of(&node.path);
            let listing = a.listings.get(&parent).cloned().unwrap_or_default();
            let name = tree::name_of(&node.path).to_string();
            let final_name = tree::unique_name(&name, &|c| listing.iter().any(|e| e.name == c), node.dir);
            let to = tree::join_path(&parent, &final_name);
            if a.engine.fs_copy(std::path::Path::new(&node.path), std::path::Path::new(&to)).is_ok() {
                read_dir(a, &parent);
                a.vcs_status = a.engine.vcs_status().unwrap_or_default();
                tree_reveal(a, &to);
            }
            true
        }
        Key::Escape => {
            if !a.tree_query.is_empty() {
                // Escape clears the speed-search query (Tree.tsx:508-511).
                a.tree_query.clear();
                return true;
            }
            false
        }
        Key::Insert if m.alt => {
            // Alt+Insert / Ctrl+Enter / ⌘N: IDEA's New popup (ProjectView.tsx:735-738, g04-99).
            a.new_popup = true;
            a.new_popup_row = 0;
            a.new_popup_query = TextEdit::default();
            true
        }
        Key::Backspace if m.cmd => {
            // ⌘⌫ deleteSelection (g04-103; macOS arm, kept for parity on this Windows shell).
            tree_begin_delete(a);
            true
        }
        Key::Text(ch) if ch.chars().count() == 1 && !m.cmd && !m.alt && !m.logo => {
            // Speed search: unmodified typing accumulates the query and jumps (Tree.tsx:487-496).
            let c = ch.chars().next().unwrap();
            if c == ' ' && a.tree_query.is_empty() {
                return false;
            }
            tree_type(a, c)
        }
        _ => false,
    }
}

/// The ⌘N / Alt+Insert New popup (g04-99): 280px wide, search row (aria "Search for file
/// type"), rows 24px, max-height 420, list aria "File types"; the reference lists
/// newMenuItems(parent) — File / Directory (+contributed templates, none ship in GitRune).
pub fn new_popup_card(s: &App, k: &Kit) -> Option<El> {
    if !s.new_popup {
        return None;
    }
    let t = theme::tokens();
    let q = s.new_popup_query.text.clone();
    let items: [(&str, &'static Icon, tree::NewKind); 2] =
        [("File", &fileicons::FT_FILE, tree::NewKind::File), ("Directory", &fileicons::FOLDER, tree::NewKind::Dir)];
    let matches: Vec<&(&str, &'static Icon, tree::NewKind)> =
        items.iter().filter(|(label, _, _)| q.is_empty() || model::fuzzy_match(label, &q).is_some()).collect();
    let mut list = col().key("new-popup-list").role("listbox").label("File types").gap(2.0).w_full();
    for (i, (label, ic, kind)) in matches.iter().enumerate() {
        let selected = s.new_popup_row == i;
        let kind = *kind;
        list = list.child(
            row()
                .key(format!("new-popup-row-{label}"))
                .role("option")
                .label(label.to_string())
                .a11y_selected(selected)
                .w_full()
                .h(24.0)
                .shrink()
                .items_center()
                .gap(6.0)
                .pl(6.0)
                .pr(6.0)
                .radius(4.0)
                .fill(if selected { t.bg_tree_selected } else { rune::Color::TRANSPARENT })
                .hover(t.bg_tree_hover)
                .child(glyph(ic, 16.0).color(t.fg_muted))
                .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong).label(label.to_string()))
                .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                    a.new_popup = false;
                    tree_begin_new(a, kind, None);
                    // Stable key + explicit focus (W3 leftover: autofocus only fires on mount).
                    tx.focus_when_shown("tree-inline-input", false);
                }),
        );
    }
    if matches.is_empty() {
        list = list.child(text("No matching items").key("new-popup-empty").font(k.ty.small).color(t.fg_faint));
    }
    let field = TextInput::new(&s.new_popup_query)
        .label("Search for file type")
        .placeholder("Search for file type")
        .plain()
        .width(None)
        .autofocus()
        .on_edit(|a: &mut App| &mut a.new_popup_query)
        .build(k)
        .key("new-popup-search")
        .w_full();
    Some(
        col()
            .key("new-popup")
            .role("dialog")
            .label("New")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .child(
                col()
                    .key("new-popup-card")
                    .absolute(120.0, 180.0)
                    .w(280.0)
                    .shrink()
                    .gap(4.0)
                    .padding(6.0)
                    .radius(theme::radius_popup())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(field)
                    .child(list),
            )
            // Click outside the card closes the popup.
            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.new_popup = false),
    )
}

/// The Delete confirm dialog (operations.ts:479-491 `confirmChecked`: title "Delete", ok
/// "Delete", the remembered "Safe delete (with usage search)" checkbox at ≤20 files; danger
/// tone — ProjectView delete dialog, g04-60/63/121).
pub fn delete_confirm_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.delete_dialog.as_ref()?;
    let t = theme::tokens();
    let searchable = !d.folders && d.names.len() <= 20;
    let question = tree::delete_question(&d.names, d.folders);
    let body = format!("{question} Items are moved to the Trash.");
    let checked = d.safe_checked;
    Some(
        col()
            .key("delete-dialog")
            .role("alertdialog")
            .label("Delete")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("delete-dialog-card")
                    .w(420.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: centered titled dialog = --radius-dialog 10
                    // (Dialog.module.css:29-31; tokens.css:270) — was systemic popup-8.
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(text("Delete").key("delete-dialog-title").font(k.ty.ui_medium).color(t.fg_strong))
                    .child(text(body.clone()).key("delete-dialog-body").font(k.ty.ui).color(t.fg_strong).label(body))
                    .child(if searchable {
                        row()
                            .key("delete-dialog-checkbox")
                            .role("checkbox")
                            .label("Safe delete (with usage search)")
                            .a11y_selected(checked)
                            .gap(6.0)
                            .items_center()
                            .h(20.0)
                            .shrink()
                            .child(glyph(&icons::CHECK, 14.0).color(if checked { t.accent } else { t.fg_faint }))
                            .child(text("Safe delete (with usage search)").font(k.ty.ui).color(t.fg_strong))
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                if let Some(d) = a.delete_dialog.as_mut() {
                                    d.safe_checked = !d.safe_checked;
                                }
                            })
                    } else {
                        row().key("delete-dialog-checkbox-none").h(0.0)
                    })
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.delete_dialog = None)
                                    .build(k)
                                    .key("delete-dialog-cancel"),
                            )
                            .child(
                                theme::dialog_button("Delete")
                                    .variant(ButtonVariant::Danger)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                        tree_commit_delete(a);
                                    })
                                    .build(k)
                                    .key("delete-dialog-delete"),
                            ),
                    ),
            ),
    )
}

/// The Rename dialog (⇧F6 → IDEA's Rename; in GitRune an on-disk rename only,
/// fileRefactor.ts:1-7). promptInput-style card (the W1 group-prompt pattern), aria "New name"
/// (g04-38/54/57).
pub fn rename_card(s: &App, k: &Kit) -> Option<El> {
    let e = s.editing.as_ref().filter(|e| e.kind == EditingKind::Rename)?;
    let t = theme::tokens();
    let trimmed = e.edit.text.trim().to_string();
    let valid = !trimmed.is_empty() && e.error.is_none();
    let current = tree::name_of(&e.path).to_string();
    Some(
        col()
            .key("rename-dialog")
            .role("dialog")
            .label("Rename")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("rename-dialog-card")
                    .w(420.0)
                    .shrink()
                    .gap(10.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(text("Rename").key("rename-dialog-title").font(k.ty.ui_medium).color(t.fg_strong))
                    .child(text(format!("{current} \u{2192} {trimmed}")).font(k.ty.ui).color(t.fg_muted))
                    .child(
                        TextInput::new(&e.edit)
                            .label("New name")
                            .placeholder("New name")
                            .plain()
                            .width(None)
                            .autofocus()
                            .invalid(e.error.is_some())
                            .on_edit(|a: &mut App| match &mut a.editing {
                                Some(ed) => &mut ed.edit,
                                None => &mut a.search,
                            })
                            .build(k)
                            .key("rename-dialog-name"),
                    )
                    .child(match e.error.clone() {
                        Some(err) => text(err.clone())
                            .key("rename-dialog-error")
                            .role("alert")
                            .font(k.ty.small)
                            .color(t.danger)
                            .label(err),
                        None => row().key("rename-dialog-error-empty").h(0.0),
                    })
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.editing = None)
                                    .build(k)
                                    .key("rename-dialog-cancel"),
                            )
                            .child(
                                theme::dialog_button("Rename")
                                    .variant(ButtonVariant::Submit)
                                    .disabled(!valid)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                        tree_commit_rename(a);
                                    })
                                    .build(k)
                                    .key("rename-dialog-ok"),
                            ),
                    ),
            ),
    )
}

/// Put Label… (localHistoryActions.ts:12-22: dialog title "Put Label", notification
/// "Label '<value>' added to Local History"; IPC history_put_label, commands/history.rs:25).
pub fn put_label_card(s: &App, k: &Kit) -> Option<El> {
    let edit = s.put_label.as_ref()?;
    let t = theme::tokens();
    let value = edit.text.trim().to_string();
    Some(
        col()
            .key("put-label-dialog")
            .role("dialog")
            .label("Put Label")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("put-label-card")
                    .w(420.0)
                    .shrink()
                    .gap(10.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(text("Put Label").key("put-label-title").font(k.ty.ui_medium).color(t.fg_strong))
                    .child(
                        TextInput::new(edit)
                            .label("Label")
                            .placeholder("Label")
                            .plain()
                            .width(None)
                            .autofocus()
                            .on_edit(|a: &mut App| match &mut a.put_label {
                                Some(p) => p,
                                None => &mut a.search,
                            })
                            .build(k)
                            .key("put-label-value"),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.put_label = None)
                                    .build(k)
                                    .key("put-label-cancel"),
                            )
                            .child(
                                theme::dialog_button("OK")
                                    .variant(ButtonVariant::Submit)
                                    .disabled(value.is_empty())
                                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                                        a.put_label = None;
                                        match local_history(a) {
                                            Some(h) if !value.is_empty() => {
                                                let root = std::path::PathBuf::from(&a.root_path);
                                                match h.put_label(&root, &value) {
                                                    // localHistoryActions.ts:20-24: INFO balloon, key
                                                    // "localHistory.label", verbatim title.
                                                    Ok(()) => {
                                                        crate::app::push_notification(
                                                            a,
                                                            crate::notify::Request::new(
                                                                crate::notify::Level::Info,
                                                                format!("Label '{value}' added to Local History"),
                                                            )
                                                            .key("localHistory.label"),
                                                        );
                                                    }
                                                    // :27 ERROR "Cannot put label" + message body.
                                                    Err(e) => {
                                                        crate::app::notify_error(a, "Cannot put label", &e.to_string())
                                                    }
                                                }
                                            }
                                            // Shell-only arm (the reference's history_put_label
                                            // either resolves or throws): reported as an error
                                            // balloon with the same title (NOTE D-6).
                                            _ => crate::app::notify_error(
                                                a,
                                                "Cannot put label",
                                                "Local History is unavailable for this project",
                                            ),
                                        }
                                    })
                                    .build(k)
                                    .key("put-label-ok"),
                            ),
                    ),
            ),
    )
}

/// Local History › Show History (LocalHistory.tsx via vcs.localHistory: the DirectoryHistory
/// rows, newest first; a row restores its snapshot through content → write, the
/// history_restore semantics, commands/history.rs:33).
pub fn local_history_card(s: &App, k: &Kit) -> Option<El> {
    let path = s.local_history.clone()?;
    let t = theme::tokens();
    let rows = s.local_history_rows.clone();
    let mut list = col().key("local-history-list").gap(2.0).w_full().min_h(80.0).scroll(ScrollSpec::default());
    for (i, (p, label, ts)) in rows.iter().enumerate() {
        let (p, label, ts) = (p.clone(), label.clone(), *ts);
        list = list.child(
            row()
                .key(format!("local-history-row-{i}"))
                .role("button")
                .label(format!("{label} \u{2014} {p}"))
                .help(format!("Restore this snapshot: {p}"))
                .w_full()
                .h(22.0)
                .shrink()
                .items_center()
                .gap(8.0)
                .pl(6.0)
                .pr(6.0)
                .radius(4.0)
                .hover(t.bg_tree_hover)
                .child(text(label.clone()).font(k.ty.ui).color(t.fg_strong).label(label.clone()).truncate())
                .child(text(history_time(ts)).font(k.ty.small).color(t.fg_faint).label(history_time(ts)))
                .child(text(p.clone()).font(k.ty.small).color(t.fg_subtle).truncate().label(p.clone()))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    // Restore: fetch this snapshot's content and write it back (real IO).
                    let Some(h) = local_history(a) else { return };
                    let id = snapshot_id(&h, &p, ts);
                    match id.and_then(|id| h.content(&id).ok()) {
                        Some(text) => {
                            if std::fs::write(std::path::Path::new(&p), text).is_ok() {
                                read_dir(a, &tree::parent_of(&p));
                                a.vcs_status = a.engine.vcs_status().unwrap_or_default();
                                // LocalHistory.tsx:105-106 runOp success: `{baseName} reverted`
                                // (group defaults to system here; this screen is not vcs-group).
                                crate::app::push_notification(
                                    a,
                                    crate::notify::Request::new(
                                        crate::notify::Level::Info,
                                        format!("{} reverted", tree::name_of(&p)),
                                    ),
                                );
                            }
                        }
                        // Shell-only reachability arm: reported as info (NOTE D-6).
                        None => crate::app::notify(a, "no Local History snapshot"),
                    }
                }),
        );
    }
    if rows.is_empty() {
        list = list.child(
            text("No Local History for this item")
                .key("local-history-empty")
                .font(k.ty.ui)
                .color(t.fg_muted)
                .pl(8.0)
                .pt(6.0),
        );
    }
    Some(
        col()
            .key("local-history-dialog")
            .role("dialog")
            .label("Local History")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("local-history-card")
                    .w(560.0)
                    .shrink()
                    .gap(10.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(
                        row()
                            .gap(8.0)
                            .items_center()
                            .child(text("Local History").font(k.ty.ui_medium).color(t.fg_strong))
                            .child(text(tree::name_of(&path)).font(k.ty.small).color(t.fg_muted).truncate())
                            .child(row().grow(1.0).w_full())
                            .child(
                                theme::dialog_button("Close")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.local_history = None)
                                    .build(k)
                                    .key("local-history-close"),
                            ),
                    )
                    .child(list),
            )
            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.local_history = None),
    )
}

/// Hinnant's civil_from_days (the same algorithm as model.rs's private helper, model.rs:267).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if mo <= 2 { y + 1 } else { y }, mo, d)
}

/// `history_time`: `MM-dd HH:mm` (the list timestamp shape; formatDate/formatTime,
/// vcs/model.ts:116-122 simplified to the same locale-free form).
/// Hotfix 11: the old hardcoded `+ 8 * 3600` (W3-era convention) rendered the LOCAL date
/// and clock only while the box itself sat at UTC+8 — same root cause as the hf10 log
/// columns. The live wrapper now reads the single offset lane `log::local_offset_secs()`
/// and reuses the hf10 seams (`local_day_at` + `clock_at`) for the day/clock halves.
fn history_time(ms: f64) -> String {
    history_time_at(ms, crate::log::local_offset_secs())
}

/// Offset-injected core (pure; the injection seam for tests — offset 0 = UTC frame).
fn history_time_at(ms: f64, offset_secs: i64) -> String {
    let (y, mo, d) = civil_from_days(crate::log::local_day_at(ms, offset_secs));
    format!("{y:04}-{mo:02}-{d:02} {}", crate::log::clock_at(ms, offset_secs))
}

/// The shell's Local History store: the recents dir (the reference keeps it under the project's
/// `.gitrune` folder; writing into the repo is out of this slice's file policy — NOTE in
/// coverage, the store API `ide_workspace::LocalHistory::open` matches commands/history.rs).
pub fn local_history(s: &App) -> Option<ide_workspace::LocalHistory> {
    if s.root_path.is_empty() {
        return None;
    }
    ide_workspace::LocalHistory::open(&s.engine.config_dir().join("history"), std::path::Path::new(&s.root_path)).ok()
}

/// The snapshot id of one row (list again and match path+timestamp; snapshots only — labels
/// carry no content, history.rs:24-32).
fn snapshot_id(h: &ide_workspace::LocalHistory, path: &str, ts: f64) -> Option<String> {
    let dir = tree::parent_of(path);
    let hd = h.list_dir(std::path::Path::new(&dir)).ok()?;
    hd.entries
        .iter()
        .find(|e| {
            e.timestamp_ms == ts
                && ide_core::ipc_path::to_ipc(e.path.as_ref()) == path
                && e.kind == ide_workspace::HistoryKind::Snapshot
        })
        .map(|e| e.id.clone())
}

/// `history_list_dir` (commands/history.rs:14): the node's snapshots newest first. Files list
/// their parent folder and filter to their own path (DirectoryHistory is folder-scoped).
pub fn list_local_history(s: &App, path: &str, dir: bool) -> Vec<(String, String, f64)> {
    let Some(h) = local_history(s) else { return Vec::new() };
    let target = if dir { std::path::PathBuf::from(path) } else { std::path::PathBuf::from(tree::parent_of(path)) };
    match h.list_dir(&target) {
        Ok(hd) => hd
            .entries
            .iter()
            .filter(|e| dir || ide_core::ipc_path::to_ipc(e.path.as_ref()) == path)
            .take(60)
            .map(|e| (ide_core::ipc_path::to_ipc(e.path.as_ref()), e.label.clone(), e.timestamp_ms))
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// vcs_stage (commands/vcs.rs:203): `git add` for the selection off the UI thread, then refresh
/// the decoration snapshot through the poll.
pub fn stage_paths(s: &mut App, paths: Vec<std::path::PathBuf>) {
    if paths.is_empty() {
        notify(s, "Add to VCS: select files first");
        return;
    }
    crate::app::spawn_git_quiet(s, "Add to VCS", move |e: &crate::engine::Engine| e.vcs_stage(&paths));
    crate::app::tree_reload_soon(s);
}

/// vcs_add_to_ignore (vcs.rs:209): append literal rules (real).
pub fn add_to_ignore(s: &mut App, paths: Vec<std::path::PathBuf>, dest: ide_vcs::IgnoreDestination) {
    if paths.is_empty() {
        notify(s, "Add to .gitignore: select files first");
        return;
    }
    let label = match dest {
        ide_vcs::IgnoreDestination::Gitignore => "Add to .gitignore",
        ide_vcs::IgnoreDestination::LocalExclude => "Add to .git/info/exclude",
    };
    crate::app::spawn_git_quiet(s, label, move |e: &crate::engine::Engine| {
        e.vcs_add_to_ignore(&paths, dest).map(|_| ())
    });
    crate::app::tree_reload_soon(s);
}

/// vcs_blame (commands/vcs.rs:70) runs for real; the annotation gutter pane ships with W13, so
/// the leading author lines answer through the toast (NOTE in coverage).
pub fn blame_path(s: &mut App, path: String) {
    crate::app::spawn_git_quiet(s, &format!("Annotate {}", tree::name_of(&path)), move |e: &crate::engine::Engine| {
        let lines = e.vcs_blame(std::path::Path::new(&path))?;
        let head: Vec<String> = lines.iter().take(2).map(|l| format!("{} ({})", l.summary, l.author)).collect();
        eprintln!("gitrune: blame {} -> {} lines", path, lines.len());
        if head.is_empty() {
            return Err("file has no blame (untracked?)".to_string());
        }
        Ok(())
    });
}

/// Executes the project-view ids against the tree state (the reference resolves them through
/// executeAction; ids live in the actions.rs registry). Returns true when consumed.
pub fn tree_dispatch(s: &mut App, id: &str, tx: &mut dyn crate::app::UiOps) -> bool {
    let nodes = tree_selected_nodes(s);
    match id {
        // New › File / Directory (contextMenu.ts:70-77 beginNew, g04-44/45).
        "project.newFile" => {
            s.tree_menu.close();
            tree_begin_new(s, tree::NewKind::File, None);
            tx.focus_key("tree-inline-input");
            true
        }
        "project.newFolder" => {
            s.tree_menu.close();
            tree_begin_new(s, tree::NewKind::Dir, None);
            tx.focus_key("tree-inline-input");
            true
        }
        // file.new (native File › New… while a project is open, shellActions/menu spec) creates
        // inline at the selection too (actions.ts:260-270).
        "file.new" => {
            tree_begin_new(s, tree::NewKind::File, None);
            tx.focus_key("tree-inline-input");
            true
        }
        // W12: project.newInThisDirectory (actions.ts:248): the same New popup, opened at the
        // selection (the reference passes the directory context; the shell creates inline).
        "project.newInThisDirectory" => {
            s.tree_menu.close();
            s.new_popup = true;
            true
        }
        "project.cut" => {
            s.tree_menu.close();
            tree_copy_selection(s, true, tx);
            true
        }
        "project.copy" => {
            s.tree_menu.close();
            tree_copy_selection(s, false, tx);
            true
        }
        "project.paste" => {
            s.tree_menu.close();
            tree_paste(s);
            true
        }
        "project.copyAbsolutePath" => {
            tree_copy_paths(s, "absolute", tx);
            true
        }
        "project.copyRelativePath" => {
            tree_copy_paths(s, "relative", tx);
            true
        }
        "project.copyFileName" => {
            tree_copy_paths(s, "name", tx);
            true
        }
        // Jump to Source: open every selected file (openSelection, g04-50).
        "project.open" => {
            s.tree_menu.close();
            for n in nodes.iter().filter(|n| !n.dir) {
                open_file_in_tree(s, &n.path);
            }
            true
        }
        "project.rename" => {
            s.tree_menu.close();
            tree_begin_rename(s);
            true
        }
        "project.delete" => {
            s.tree_menu.close();
            tree_begin_delete(s);
            true
        }
        // Reload from Disk: re-read every loaded folder (reloadAll, store.ts:513-516).
        "project.reloadFromDisk" => {
            s.tree_menu.close();
            let dirs: Vec<String> = s.listings.keys().cloned().collect();
            for d in dirs {
                read_dir(s, &d);
            }
            s.vcs_status = s.engine.vcs_status().unwrap_or_default();
            notify(s, "Reloaded the project tree from disk");
            true
        }
        "vcs.addToVcs" => {
            s.tree_menu.close();
            stage_paths(s, paths_of(&nodes));
            true
        }
        "vcs.ignoreShared" => {
            s.tree_menu.close();
            add_to_ignore(s, paths_of(&nodes), ide_vcs::IgnoreDestination::Gitignore);
            true
        }
        "vcs.ignoreLocal" => {
            s.tree_menu.close();
            add_to_ignore(s, paths_of(&nodes), ide_vcs::IgnoreDestination::LocalExclude);
            true
        }
        // Rollback…: vcs_discard for real (vcs.rs:232, g04-81).
        "vcs.rollback" => {
            s.tree_menu.close();
            let paths = paths_of(&nodes);
            crate::app::spawn_git_quiet(s, "Rollback", move |e: &crate::engine::Engine| e.vcs_discard(&paths));
            true
        }
        "vcs.annotate" => {
            s.tree_menu.close();
            if let Some(n) = nodes.iter().find(|n| !n.dir) {
                blame_path(s, n.path.clone());
            }
            true
        }
        "vcs.showDiff" => {
            s.tree_menu.close();
            match nodes.first() {
                // W6: open the diff viewer tab (workingDiffData: vcs_file_at + fs_read_text).
                Some(n) => crate::app::open_diff_for_path(s, &n.path, None),
                None => notify(s, "Show Diff: select a file first"),
            }
            true
        }
        "vcs.localHistory" => {
            s.tree_menu.close();
            if let Some(n) = nodes.first() {
                let dir = n.dir;
                s.local_history = Some(n.path.clone());
                s.local_history_rows = list_local_history(s, &n.path, dir);
            }
            true
        }
        "vcs.showHistory" => {
            // W12: Git › Current File › Show History (actions.ts:465 family): opens the Git
            // window on its Log tab with the file as the Paths filter (logStore.paths rule).
            s.tree_menu.close();
            match nodes.iter().find(|n| !n.root) {
                Some(n) => {
                    s.tw.show("git");
                    crate::app::save_tw_layout(s);
                    s.commit_panel.git_tab = "log";
                    let rel = tree::relative_to(&s.root_path, &n.path);
                    s.log_panel.filters.paths = vec![rel.clone()];
                    s.log_panel.rev += 1;
                    crate::app::tree_bump(s);
                    let _ = format!("Show History for {rel}");
                }
                None => crate::app::notify(s, "Show History: select a file first"),
            }
            true
        }
        "localHistory.putLabel" => {
            s.tree_menu.close();
            s.put_label = Some(TextEdit::default());
            true
        }
        "vcs.compareWithBranch" => {
            s.tree_menu.close();
            crate::app::notify(s, "Action \u{201c}vcs.compareWithBranch\u{201d} is not wired yet \u{2014} W14 owns the compare dialog (vcs_diff_revisions exists)");
            true
        }
        "diff.compareDirectories" | "diff.compareFiles" | "diff.compareWith" => {
            s.tree_menu.close();
            notify(s, "The compare window arrives with W10 (fs_compare_directories / fs_read_text)");
            true
        }
        _ => false,
    }
}

fn paths_of(nodes: &[tree::Node]) -> Vec<std::path::PathBuf> {
    nodes.iter().filter(|n| !n.root).map(|n| std::path::PathBuf::from(&n.path)).collect()
}

// ---------------------------------------------------------------------------
// The context-menu rule table (unit-testable single source of truth). The g04-95..99 hide/disable
// rules live here as plain booleans; `tree_context_entries` reads the same flags when it builds
// rows, and [`context_ids`] lists the ids that appear, in the reference's order
// (contextMenu.ts:141-421; the scenario expectations mirror contextMenu.test.ts).
// ---------------------------------------------------------------------------

/// What the menu rules look at (contextMenu.ts's locals: lead/single/nonRoot/files/inProject/…).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CtxFlags {
    /// A node is selected (the menu has a lead).
    pub has_lead: bool,
    /// Exactly one node.
    pub single: bool,
    /// The single node is a file.
    pub single_file: bool,
    /// The single node is not the project root (rename arm, contextMenu.ts:228).
    pub renameable: bool,
    /// At least one selected node is not a root (cut/copy/paste/delete/safe arms, L168/235).
    pub non_root: bool,
    /// The selection contains files (jump to source, L206).
    pub has_files: bool,
    /// Every node lies inside the project root (L151).
    pub in_project: bool,
    /// The project is a git repository (`project.isGit`, L318).
    pub is_git: bool,
    /// The internal clipboard has entries (canPaste, operations.ts:622-624).
    pub can_paste: bool,
    /// Exactly two dir nodes selected (Compare Directories, L366).
    pub two_dirs: bool,
    /// Exactly two file nodes selected (Compare Files, L375).
    pub two_files: bool,
    /// Single non-root directory inside the project (Mark Directory as, L392).
    pub markable: bool,
    /// "Always Select Opened File" is on (hides the Locate toolbar button, HeaderActions.tsx:45).
    pub autoscroll_from_source: bool,
}

/// The menu's ids in reference order for these flags (the same conditions
/// `tree_context_entries` applies; separators excluded).
pub fn context_ids(f: &CtxFlags) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = Vec::new();
    ids.push("new"); // submenu: project.newFile, project.newFolder (g04-43..45)
    ids.push("project.cut");
    ids.push("project.copy");
    ids.push("copyPath");
    ids.push("project.paste");
    if f.has_files {
        ids.push("project.open");
    }
    if f.in_project && f.single_file {
        ids.push("project.findUsages");
    }
    // find.inPath / find.replaceInPath render disabled (unregistered in GitRune, g04-52/53).
    if f.has_lead {
        ids.push("find.inPath");
        ids.push("find.replaceInPath");
    }
    // Refactor submenu (g04-53..57): hidden entirely when it has no selectable row (L129-133).
    let mut refactor: Vec<&str> = Vec::new();
    if f.renameable {
        refactor.push("project.rename");
    }
    if f.non_root {
        refactor.push("project.move");
        refactor.push("project.copyElement");
        refactor.push("project.delete"); // Safe Delete… arm
    }
    if !refactor.is_empty() {
        ids.push("refactor");
        ids.extend(refactor);
    }
    ids.push("project.delete"); // Delete… (always, L274-280)
    ids.push("openIn");
    ids.push("reveal");
    if f.single {
        ids.push("history");
        ids.push("vcs.localHistory");
        ids.push("localHistory.putLabel");
    }
    ids.push("project.reloadFromDisk");
    if f.in_project && f.is_git {
        ids.push("git");
        ids.push("vcs.commit");
        ids.push("vcs.addToVcs");
        if f.non_root {
            ids.push("gitIgnore");
            ids.push("vcs.ignoreShared");
            ids.push("vcs.ignoreLocal");
        }
        if f.single_file {
            ids.push("vcs.annotate");
        }
        ids.push("vcs.showDiff");
        ids.push("vcs.compareWithBranch");
        ids.push("vcs.showHistory");
        ids.push("vcs.rollback");
        ids.push("vcs.push");
        ids.push("vcs.update");
        ids.push("vcs.fetch");
        ids.push("vcs.merge");
        ids.push("vcs.rebase");
        ids.push("vcs.branches");
        ids.push("vcs.newBranch");
        ids.push("vcs.newTag");
        ids.push("vcs.resetHead");
        ids.push("vcs.stash");
        ids.push("vcs.unstash");
    }
    if f.two_dirs {
        ids.push("diff.compareDirectories");
    }
    if f.two_files {
        ids.push("diff.compareFiles");
    } else if f.single {
        ids.push("diff.compareWith");
    }
    if f.markable {
        ids.push("markAs");
    }
    ids
}

impl CtxFlags {
    /// Derives the flags from the current selection (contextMenu.ts's opening computation).
    pub fn from_nodes(nodes: &[tree::Node], root: &str, is_git: bool, can_paste: bool) -> Self {
        let lead = nodes.first();
        let single = nodes.len() == 1;
        let non_root = nodes.iter().any(|n| !n.root);
        let in_project = !root.is_empty() && nodes.iter().all(|n| tree::is_same_or_inside(&n.path, root));
        let single_dir_nonroot = single && lead.is_some_and(|n| n.dir && !n.root && n.placeholder.is_none());
        Self {
            has_lead: lead.is_some(),
            single,
            single_file: single && lead.is_some_and(|n| !n.dir && n.placeholder.is_none()),
            renameable: single && lead.is_some_and(|n| !n.root),
            non_root,
            has_files: nodes.iter().any(|n| !n.dir),
            in_project,
            is_git,
            can_paste,
            two_dirs: nodes.len() == 2 && nodes.iter().all(|n| n.dir),
            two_files: nodes.len() == 2 && nodes.iter().filter(|n| !n.dir).count() == 2,
            markable: in_project && single_dir_nonroot,
            autoscroll_from_source: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(path: &str, dir: bool, root: bool) -> tree::Node {
        tree::Node {
            key: path.into(),
            path: path.into(),
            chain: vec![path.into()],
            label: tree::name_of(path).into(),
            dir,
            root,
            ignored: false,
            excluded: false,
            symlink: false,
            placeholder: None,
            detail: None,
        }
    }

    const ROOT: &str = "C:/p";

    /// Hotfix 11: `history_time` on the injected offset seam. The old hardcoded +8 render
    /// survives verbatim as the explicit 28 800 case; offset 0 is the UTC frame; the live
    /// wrapper must equal the seam at the machine offset (never a literal zone value).
    #[test]
    fn h11_history_time_follows_the_injected_offset() {
        // 2024-01-05T20:30:00Z.
        let ms = 1_704_486_600_000.0;
        assert_eq!(history_time_at(ms, 0), "2024-01-05 20:30", "UTC frame");
        assert_eq!(history_time_at(ms, 28_800), "2024-01-06 04:30", "the old +08:00 render");
        assert_eq!(history_time_at(ms, -2 * 3600), "2024-01-05 18:30", "west of UTC");
        // Same ms, two zones: exactly 8 h apart on the same instant (day bucket moves with it).
        assert_ne!(history_time_at(ms, 0), history_time_at(ms, 28_800));
        assert_eq!(history_time(ms), history_time_at(ms, crate::log::local_offset_secs()));
        // Negative epoch stays on the Euclidean day frame (no truncation bug).
        assert_eq!(history_time_at(-1.0, 0), "1969-12-31 23:59");
    }

    #[test]
    fn project_root_menu_has_no_refactor_arms() {
        // contextMenu.test.ts:177-185: the root yields no Rename/Move/Copy/Safe-Delete rows.
        let f = CtxFlags::from_nodes(&[node(ROOT, true, true)], ROOT, true, false);
        let ids = context_ids(&f);
        assert!(!ids.contains(&"project.rename"));
        assert!(!ids.contains(&"project.move"));
        assert!(!ids.contains(&"refactor"));
        // Delete… is always present (disabled by the caller's rule, not hidden).
        assert!(ids.contains(&"project.delete"));
        // No Mark Directory as for the root (contextMenu.ts:392 !root).
        assert!(!ids.contains(&"markAs"));
    }

    #[test]
    fn file_menu_lists_the_full_git_group() {
        let f = CtxFlags::from_nodes(&[node("C:/p/a.rs", false, false)], ROOT, true, true);
        assert!(f.single_file && f.in_project && f.renameable && f.can_paste);
        let ids = context_ids(&f);
        for want in [
            "new",
            "project.cut",
            "project.copy",
            "copyPath",
            "project.paste",
            "project.open",
            "project.findUsages",
            "project.rename",
            "project.move",
            "project.copyElement",
            "project.delete",
            "history",
            "vcs.localHistory",
            "localHistory.putLabel",
            "project.reloadFromDisk",
            "vcs.commit",
            "vcs.addToVcs",
            "vcs.ignoreShared",
            "vcs.annotate",
            "vcs.showDiff",
            "vcs.rollback",
            "vcs.push",
            "vcs.unstash",
            "diff.compareWith",
        ] {
            assert!(ids.contains(&want), "missing {want} in {ids:?}");
        }
        // Mark Directory as: dirs only.
        assert!(!ids.contains(&"markAs"));
    }

    #[test]
    fn directory_menu_adds_mark_and_two_dirs_compare() {
        let one = CtxFlags::from_nodes(&[node("C:/p/src", true, false)], ROOT, false, false);
        let ids = context_ids(&one);
        assert!(ids.contains(&"markAs"));
        // No git group outside a git project (contextMenu.ts:318).
        assert!(!ids.contains(&"vcs.commit"));
        assert!(!ids.contains(&"diff.compareWith") == false);
        let two =
            CtxFlags::from_nodes(&[node("C:/p/src", true, false), node("C:/p/docs", true, false)], ROOT, true, false);
        assert!(two.two_dirs);
        let ids2 = context_ids(&two);
        assert!(ids2.contains(&"diff.compareDirectories"));
        // Multi-selection: no single-node arms.
        assert!(!ids2.contains(&"project.rename"));
        assert!(!ids2.contains(&"diff.compareWith"));
    }
}
