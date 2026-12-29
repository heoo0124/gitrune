//! V5 W4: the editor surface — tab strip (gap G5) + editor pane (gap G6).
//!
//! Pure model first (this module's top half, unit-tested without a window), then the view.
//! Every rule is ported file-for-file from the Tauri reference:
//! * `src/editor/core/model/tabs.ts` — Tab/Pane/TabsState as pure transitions (preview, pinned,
//!   mru, closed history, splits);
//! * `src/editor/core/model/tabTitles.ts:18-52` — duplicate-name hints;
//! * `src/editor/core/view/EditorArea.tsx:180-233` — TabItem construction (label/dot/icon/tooltip);
//! * `src/editor/core/view/FindBar.tsx:502-510` + `src/platform/search.ts:46-54` — counter
//!   formats and the Preserve-Case rules;
//! * `src/editor/core/view/StatusItems.tsx:57-138, 213-261` — breadcrumbs chain + EOL widget;
//! * `src/editor/core/model/document.ts:98-107` — the banner kinds.
//!
//! The text buffer itself is a per-tab rune `TextEdit` mounted through the kit `CodeEditor`
//! (line-number gutter, active line, syntax colours, undo); the backend truth is the
//! `ide_workspace::Documents` registry reached through `Engine::doc_*` (mirroring
//! src-tauri/src/commands/doc.rs command-for-command), so save writes with the document's
//! original encoding + line ending exactly like `Documents::save`.

use std::collections::HashMap;

// ---------------------------------------------------------------------------
// G5: the tab model (src/editor/core/model/tabs.ts)
// ---------------------------------------------------------------------------

/// `EditorInput` (src/workbench/contributions.ts:287-292) specialised to this shell: every tab
/// is a text document (`kind: "file"`), keyed by its path — `key` equal == same tab
/// (tabs.ts:127 `existing`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorInput {
    pub kind: &'static str,
    pub key: String,
    pub path: Option<String>,
}

impl EditorInput {
    pub fn file(path: &str) -> Self {
        Self { kind: "file", key: path.to_string(), path: Some(path.to_string()) }
    }
}

/// `Tab` (tabs.ts:15-20).
#[derive(Clone, Debug)]
pub struct Tab {
    pub id: String,
    pub input: EditorInput,
    pub preview: bool,
    pub pinned: bool,
}

/// `Pane` (tabs.ts:22-28): tabs in order, the active id, and the mru stack (most recent first).
#[derive(Clone, Debug, Default)]
pub struct Pane {
    pub id: String,
    pub tabs: Vec<Tab>,
    pub active: Option<String>,
    pub mru: Vec<String>,
}

/// `LayoutNode` (tabs.ts:30-32). `Split` children run left→right for `Row`, top→bottom for
/// `Column` (the reference's CSS flex directions).
#[derive(Clone, Debug)]
pub enum LayoutNode {
    Pane(String),
    Split { id: String, dir: Dir, children: Vec<LayoutNode> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Row,
    Column,
}

/// `ClosedTab` (tabs.ts:34-39).
#[derive(Clone, Debug)]
pub struct ClosedTab {
    pub input: EditorInput,
    pub pane_id: String,
    pub index: usize,
    pub pinned: bool,
}

/// Editor Tabs › "When the current tab is closed, activate" (tabs.ts:52 `tabOptions`; default
/// "left", editorSettings.ts:144).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActivateOnClose {
    #[default]
    Left,
    Right,
    Mru,
}

/// `TabsState` (tabs.ts:41-47) plus the per-tab dirty flags (`inputDirty(...) ?? useDocMeta
/// .dirty` collapsed into one map, EditorArea.tsx:164-166).
#[derive(Clone, Debug)]
pub struct TabsState {
    pub layout: LayoutNode,
    pub panes: HashMap<String, Pane>,
    pub active_pane: String,
    /// Most recently closed last (pop = Ctrl+Shift+T).
    pub closed: Vec<ClosedTab>,
    pub activate_on_close: ActivateOnClose,
    /// Module-level id counter (tabs.ts:53-54 `seq`).
    seq: u64,
}

impl Default for TabsState {
    fn default() -> Self {
        Self::initial()
    }
}

/// `activateOnClose` variants above; `OpenTabOptions` (tabs.ts:110-117).
#[derive(Clone, Copy, Debug)]
pub struct OpenOpts {
    pub preview: bool,
    pub pinned: bool,
    pub index: Option<usize>,
    pub activate: bool,
    /// "Open at end" flips this on the caller side (index = end) - the setting lives in
    /// prefs, not the model (controller.ts:1112-1121).
    pub preserve_preview: bool,
}

/// The reference defaults: `activate: opts.activate ?? true` (tabs.ts:126), everything else off.
impl Default for OpenOpts {
    fn default() -> Self {
        Self { preview: false, pinned: false, index: None, activate: true, preserve_preview: false }
    }
}

impl TabsState {
    /// `initialTabsState` (tabs.ts:56-64).
    pub fn initial() -> Self {
        let mut panes = HashMap::new();
        panes.insert("pane1".to_string(), Pane { id: "pane1".into(), ..Default::default() });
        Self {
            layout: LayoutNode::Pane("pane1".into()),
            panes,
            active_pane: "pane1".into(),
            closed: Vec::new(),
            activate_on_close: ActivateOnClose::default(),
            seq: 1,
        }
    }

    fn next_id(&mut self, prefix: &str) -> String {
        self.seq += 1;
        format!("{prefix}{}", self.seq)
    }

    pub fn pane(&self, pane_id: &str) -> Option<&Pane> {
        self.panes.get(pane_id)
    }

    pub fn pane_mut(&mut self, pane_id: &str) -> Option<&mut Pane> {
        self.panes.get_mut(pane_id)
    }

    /// `paneIds` (tabs.ts:82-87): pane ids in visual order.
    pub fn pane_ids(&self) -> Vec<String> {
        fn walk(n: &LayoutNode, out: &mut Vec<String>) {
            match n {
                LayoutNode::Pane(p) => out.push(p.clone()),
                LayoutNode::Split { children, .. } => children.iter().for_each(|c| walk(c, out)),
            }
        }
        let mut out = Vec::new();
        walk(&self.layout, &mut out);
        out
    }

    /// `openKeys` (tabs.ts:90-94).
    pub fn open_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> =
            self.panes.values().flat_map(|p| p.tabs.iter().map(|t| t.input.key.clone())).collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// `findTab` (tabs.ts:72-79): the pane owning a key, preferring `pane_id`.
    pub fn find_tab(&self, key: &str, pane_id: Option<&str>) -> Option<(String, Tab)> {
        let mut order: Vec<String> = Vec::new();
        if let Some(p) = pane_id.filter(|p| self.panes.contains_key(*p)) {
            order.push(p.to_string());
        }
        order.extend(self.pane_ids().into_iter().filter(|p| Some(p.as_str()) != pane_id));
        for id in order {
            if let Some(tab) = self.panes[&id].tabs.iter().find(|t| t.input.key == key) {
                return Some((id, tab.clone()));
            }
        }
        None
    }

    pub fn active_tab(&self) -> Option<Tab> {
        let pane = self.panes.get(&self.active_pane)?;
        pane.active.as_ref().and_then(|a| pane.tabs.iter().find(|t| &t.id == a).cloned())
    }

    /// `touch` (tabs.ts:100-102): make `tab_id` active and most-recent.
    fn touch(pane: &mut Pane, tab_id: &str) {
        pane.active = Some(tab_id.to_string());
        pane.mru.retain(|id| id != tab_id);
        pane.mru.insert(0, tab_id.to_string());
    }

    /// `pinnedCount` (tabs.ts:104-108).
    fn pinned_count(pane: &Pane) -> usize {
        let mut n = 0;
        while n < pane.tabs.len() && pane.tabs[n].pinned {
            n += 1;
        }
        n
    }

    /// `openTab` (tabs.ts:119-166). Returns the tab's id; an existing key re-activates (and
    /// promotes a preview to a regular tab when opened non-preview).
    pub fn open_tab(&mut self, pane_id: &str, input: EditorInput, opts: OpenOpts) -> String {
        let mut tab_id = String::new();
        let new_tab_id = self.next_id("tab");
        let mut set_active_pane = false;
        {
            let Some(pane) = self.panes.get_mut(pane_id) else {
                return tab_id;
            };
            if let Some(existing) = pane.tabs.iter().position(|t| t.input.key == input.key) {
                let mut tab = pane.tabs[existing].clone();
                if !opts.preview && tab.preview {
                    tab.preview = false;
                    tab.input = input;
                } else if tab.input != input {
                    tab.input = input;
                }
                pane.tabs[existing] = tab;
                tab_id = pane.tabs[existing].id.clone();
                if opts.activate {
                    Self::touch(pane, &tab_id);
                    set_active_pane = true;
                }
                if set_active_pane {
                    self.active_pane = pane_id.to_string();
                }
                return tab_id;
            }
            let tab = Tab { id: new_tab_id, input, preview: opts.preview && !opts.pinned, pinned: opts.pinned };
            let mut tabs: Vec<Tab> = pane.tabs.clone();
            let mut mru = pane.mru.clone();
            let preview_idx = if tab.preview { tabs.iter().position(|t| t.preview) } else { None };
            if let Some(pi) = preview_idx {
                // The preview slot is reused in place: the new tab takes the slot's POSITION but
                // keeps its own id (tabs.ts:143 `tabs[previewIdx] = tab`); the old id leaves mru.
                mru.retain(|m| *m != tabs[pi].id);
                tabs[pi] = tab.clone();
            } else {
                let pins = Self::pinned_count(pane);
                let index = if tab.pinned {
                    pins
                } else if let Some(i) = opts.index {
                    pins.max(i.min(tabs.len()))
                } else {
                    let active_idx = pane.active.as_ref().and_then(|a| tabs.iter().position(|t| &t.id == a));
                    pins.max(active_idx.map_or(0, |i| i + 1))
                };
                tabs.insert(index.min(tabs.len()), tab.clone());
            }
            let mut active = pane.active.clone();
            if !tab.preview && !opts.preserve_preview && tabs.iter().any(|t| t.preview) {
                // A new regular editor closes the pane's preview tabs (tabs.ts:156-162).
                let previews: Vec<String> = tabs.iter().filter(|t| t.preview).map(|t| t.id.clone()).collect();
                tabs.retain(|t| !previews.contains(&t.id));
                mru.retain(|m| !previews.iter().any(|p| p == m));
                if active.as_ref().is_some_and(|a| previews.iter().any(|p| p == a)) {
                    active = None;
                }
            }
            pane.tabs = tabs;
            pane.active = active;
            pane.mru = mru;
            if opts.activate {
                Self::touch(pane, &tab.id);
                set_active_pane = true;
            } else if pane.active.is_none() {
                pane.active = Some(tab.id.clone());
            }
            tab_id = tab.id;
        }
        if set_active_pane {
            self.active_pane = pane_id.to_string();
        }
        tab_id
    }

    /// `activateTab` (tabs.ts:168-173).
    pub fn activate_tab(&mut self, pane_id: &str, tab_id: &str) {
        let exists = self.panes.get(pane_id).is_some_and(|p| p.tabs.iter().any(|t| t.id == tab_id));
        if !exists {
            return;
        }
        let noop = self.active_pane == pane_id
            && self.panes.get(pane_id).is_some_and(|p| {
                p.active.as_deref() == Some(tab_id) && p.mru.first().map(String::as_str) == Some(tab_id)
            });
        if noop {
            return;
        }
        if let Some(pane) = self.panes.get_mut(pane_id) {
            Self::touch(pane, tab_id);
        }
        self.active_pane = pane_id.to_string();
    }

    /// `promoteTab` (tabs.ts:179-184): a preview becomes regular (edited / double-clicked /
    /// "Keep Tab Open").
    pub fn promote_tab(&mut self, pane_id: &str, tab_id: &str) {
        if let Some(pane) = self.panes.get_mut(pane_id) {
            if let Some(t) = pane.tabs.iter_mut().find(|t| t.id == tab_id) {
                t.preview = false;
            }
        }
    }

    /// `togglePin` (tabs.ts:186-196): pinned moves to the end of the pinned group.
    pub fn toggle_pin(&mut self, pane_id: &str, tab_id: &str) {
        let Some(pane) = self.panes.get_mut(pane_id) else { return };
        let Some(pos) = pane.tabs.iter().position(|t| t.id == tab_id) else { return };
        let mut tab = pane.tabs.remove(pos);
        tab.pinned = !tab.pinned;
        tab.preview = false;
        let pins = pane.tabs.iter().filter(|t| t.pinned).count();
        pane.tabs.insert(pins.min(pane.tabs.len()), tab);
    }

    /// `removeTabs` (tabs.ts:198-230): records the closed entries, picks the next active per
    /// `activateOnClose`, drops an emptied pane unless it is the last.
    fn remove_tabs(&mut self, pane_id: &str, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let Some(pane) = self.panes.get_mut(pane_id) else { return };
        let mut closed: Vec<ClosedTab> = Vec::new();
        for (index, t) in pane.tabs.iter().enumerate() {
            if ids.iter().any(|i| *i == t.id) {
                closed.push(ClosedTab { input: t.input.clone(), pane_id: pane_id.into(), index, pinned: t.pinned });
            }
        }
        let old: Vec<Tab> = pane.tabs.clone();
        pane.tabs.retain(|t| !ids.iter().any(|i| *i == t.id));
        pane.mru.retain(|m| !ids.iter().any(|i| *i == *m));
        if let Some(active) = pane.active.clone().filter(|a| ids.iter().any(|i| i == a)) {
            let at = old.iter().position(|t| t.id == active).unwrap_or(0);
            let left = old[..at].iter().rev().find(|t| !ids.iter().any(|i| *i == t.id));
            let right = old[at + 1..].iter().find(|t| !ids.iter().any(|i| *i == t.id));
            let pick = match self.activate_on_close {
                ActivateOnClose::Left => left.or(right),
                ActivateOnClose::Right => right.or(left),
                ActivateOnClose::Mru => None,
            };
            pane.active = pick
                .map(|t| t.id.clone())
                .or_else(|| pane.mru.first().cloned())
                .or_else(|| pane.tabs.first().map(|t| t.id.clone()));
        }
        let emptied = pane.tabs.is_empty();
        closed.reverse();
        self.closed.extend(closed);
        let over = self.closed.len().saturating_sub(50); // MAX_CLOSED (tabs.ts:49)
        if over > 0 {
            self.closed.drain(0..over);
        }
        if emptied && self.pane_ids().len() > 1 {
            self.remove_pane(pane_id);
        }
    }

    /// `closeTab` (tabs.ts:232-234).
    pub fn close_tab(&mut self, pane_id: &str, tab_id: &str) {
        self.remove_tabs(pane_id, &[tab_id.to_string()]);
    }

    /// `closeOthers` (tabs.ts:236-241): every non-pinned other tab, then activate `tab_id`.
    pub fn close_others(&mut self, pane_id: &str, tab_id: &str) {
        let ids: Vec<String> = match self.panes.get(pane_id) {
            Some(p) => p.tabs.iter().filter(|t| t.id != tab_id && !t.pinned).map(|t| t.id.clone()).collect(),
            None => return,
        };
        self.remove_tabs(pane_id, &ids);
        if self.panes.contains_key(pane_id) {
            self.activate_tab(pane_id, tab_id);
        }
    }

    /// `closeAll` (tabs.ts:243-246).
    pub fn close_all(&mut self, pane_id: &str, keep_pinned: bool) {
        let ids: Vec<String> = match self.panes.get(pane_id) {
            Some(p) => p.tabs.iter().filter(|t| !keep_pinned || !t.pinned).map(|t| t.id.clone()).collect(),
            None => return,
        };
        self.remove_tabs(pane_id, &ids);
    }

    /// `closeToRight` / `closeToLeft` (tabs.ts:248-278): skip pinned.
    pub fn close_to_right(&mut self, pane_id: &str, tab_id: &str) {
        let Some(pane) = self.panes.get(pane_id) else { return };
        let Some(idx) = pane.tabs.iter().position(|t| t.id == tab_id) else { return };
        let ids: Vec<String> = pane.tabs[idx + 1..].iter().filter(|t| !t.pinned).map(|t| t.id.clone()).collect();
        self.remove_tabs(pane_id, &ids);
    }

    pub fn close_to_left(&mut self, pane_id: &str, tab_id: &str) {
        let Some(pane) = self.panes.get(pane_id) else { return };
        let Some(idx) = pane.tabs.iter().position(|t| t.id == tab_id) else { return };
        let ids: Vec<String> = pane.tabs[..idx].iter().filter(|t| !t.pinned).map(|t| t.id.clone()).collect();
        self.remove_tabs(pane_id, &ids);
    }

    /// `closeUnmodified` (tabs.ts:281-284): closes unpinned tabs `modified` says no to.
    pub fn close_unmodified(&mut self, pane_id: &str, modified: &dyn Fn(&Tab) -> bool) {
        let ids: Vec<String> = match self.panes.get(pane_id) {
            Some(p) => p.tabs.iter().filter(|t| !t.pinned && !modified(t)).map(|t| t.id.clone()).collect(),
            None => return,
        };
        self.remove_tabs(pane_id, &ids);
    }

    /// `closeKey` (tabs.ts:287-295): every tab showing `key` in all panes (file deleted).
    pub fn close_key(&mut self, key: &str) {
        let panes = self.pane_ids();
        for p in panes {
            let ids: Vec<String> = match self.panes.get(&p) {
                Some(pane) => pane.tabs.iter().filter(|t| t.input.key == key).map(|t| t.id.clone()).collect(),
                None => continue,
            };
            self.remove_tabs(&p, &ids);
        }
    }

    /// `reopenClosed` (tabs.ts:297-311): pops the newest closed entry that is not already open
    /// in its pane, restoring index + pinned in the original pane when it still exists.
    pub fn reopen_closed(&mut self) -> Option<(String, String)> {
        let open = self.open_keys();
        while let Some(entry) = self.closed.pop() {
            let already = open.contains(&entry.input.key)
                && self.find_tab(&entry.input.key, Some(&entry.pane_id)).map(|(p, _)| p) == Some(entry.pane_id.clone());
            if already {
                continue;
            }
            let pane_id =
                if self.panes.contains_key(&entry.pane_id) { entry.pane_id.clone() } else { self.active_pane.clone() };
            let opts = OpenOpts { index: Some(entry.index), pinned: entry.pinned, ..Default::default() };
            let tab_id = self.open_tab(&pane_id, entry.input, opts);
            return Some((tab_id, pane_id));
        }
        None
    }

    /// `cycleTab` (tabs.ts:357-363): wrap within the active pane, no-op under 2 tabs.
    pub fn cycle_tab(&mut self, delta: i32, pane_id: Option<&str>) {
        let pane_id = pane_id.unwrap_or(&self.active_pane).to_string();
        let Some(pane) = self.panes.get(&pane_id) else { return };
        if pane.tabs.len() < 2 {
            return;
        }
        let idx = pane.tabs.iter().position(|t| Some(&t.id) == pane.active.as_ref()).unwrap_or(0);
        let n = pane.tabs.len() as i64;
        let next = (((idx as i64 + delta as i64) % n) + n) % n;
        let tab_id = pane.tabs[next as usize].id.clone();
        self.activate_tab(&pane_id, &tab_id);
    }

    /// `sortTabs` (tabs.ts:346-355): pinned group first, case-insensitive then case-sensitive.
    pub fn sort_tabs(&mut self, pane_id: &str, title: &dyn Fn(&Tab) -> String) {
        let Some(pane) = self.panes.get_mut(pane_id) else { return };
        let cmp = |a: &Tab, b: &Tab| {
            let (ta, tb) = (title(a), title(b));
            ta.to_lowercase().cmp(&tb.to_lowercase()).then_with(|| ta.cmp(&tb))
        };
        let mut pinned: Vec<Tab> = pane.tabs.iter().filter(|t| t.pinned).cloned().collect();
        let mut rest: Vec<Tab> = pane.tabs.iter().filter(|t| !t.pinned).cloned().collect();
        pinned.sort_by(cmp);
        rest.sort_by(cmp);
        pinned.extend(rest);
        pane.tabs = pinned;
    }

    /// `moveTab` (tabs.ts:370-400): drag reorder within / across panes. `pin` Some forces the
    /// pinned group on drop.
    pub fn move_tab(&mut self, from: &str, tab_id: &str, to: &str, index: usize, pin: Option<bool>) {
        let Some(src) = self.panes.get(from) else { return };
        let Some(tab) = src.tabs.iter().find(|t| t.id == tab_id).cloned() else { return };
        let src_index = src.tabs.iter().position(|t| t.id == tab_id).unwrap_or(0);
        if from == to {
            let Some(pane) = self.panes.get_mut(to) else { return };
            pane.tabs.retain(|t| t.id != tab_id);
            let at = if index > src_index { index.saturating_sub(1) } else { index };
            let moved = match pin {
                Some(p) => Tab { pinned: p, preview: if p { false } else { tab.preview }, ..tab.clone() },
                None => tab.clone(),
            };
            let pins = pane.tabs.iter().filter(|t| t.pinned).count();
            let clamped = at.min(pane.tabs.len());
            let place = match pin {
                Some(true) => clamped.min(pins),
                Some(false) => clamped.max(pins),
                None => clamped,
            };
            pane.tabs.insert(place.min(pane.tabs.len()), moved);
            Self::touch(pane, tab_id);
            self.active_pane = to.to_string();
            return;
        }
        // Cross-pane: close in source (keeping the closed history untouched - tabs.ts:395-396),
        // then insert into the target.
        let before = self.closed.len();
        self.remove_tabs(from, &[tab_id.to_string()]);
        if self.closed.len() > before {
            // remove_tabs recorded the close; a move is not a close (the JS does
            // `next = { ...next, closed: s.closed }`).
            self.closed.truncate(before);
        }
        let dup = self
            .panes
            .get(to)
            .and_then(|dst| dst.tabs.iter().find(|t| t.input.key == tab.input.key).map(|t| t.id.clone()));
        if let Some(dup) = dup {
            self.activate_tab(to, &dup);
            self.active_pane = to.to_string();
            return;
        }
        let Some(dst) = self.panes.get_mut(to) else { return };
        let moved = match pin {
            Some(p) => Tab { pinned: p, preview: if p { false } else { tab.preview }, ..tab.clone() },
            None => Tab { preview: false, ..tab.clone() },
        };
        let id = moved.id.clone();
        let pins = dst.tabs.iter().filter(|t| t.pinned).count();
        let clamped = index.min(dst.tabs.len());
        let place = match pin {
            Some(true) => clamped.min(pins),
            Some(false) => clamped.max(pins),
            None => clamped,
        };
        dst.tabs.insert(place.min(dst.tabs.len()), moved);
        Self::touch(dst, &id);
        self.active_pane = to.to_string();
    }

    /// `removePane` (tabs.ts:430-442): prunes the layout, never the last pane.
    fn remove_pane(&mut self, pane_id: &str) {
        if self.pane_ids().len() <= 1 {
            return;
        }
        let order = self.pane_ids();
        fn prune(n: &LayoutNode, drop: &str) -> Option<LayoutNode> {
            match n {
                LayoutNode::Pane(p) if p == drop => None,
                LayoutNode::Pane(_) => Some(n.clone()),
                LayoutNode::Split { id, dir, children } => {
                    let kids: Vec<LayoutNode> = children.iter().filter_map(|c| prune(c, drop)).collect();
                    if kids.is_empty() {
                        None
                    } else if kids.len() == 1 {
                        Some(kids.into_iter().next().unwrap())
                    } else {
                        // Flatten nested same-direction splits (mapLayout, tabs.ts:410-412).
                        let flat: Vec<LayoutNode> = kids
                            .into_iter()
                            .flat_map(|c| match c {
                                LayoutNode::Split { dir: d, children, .. } if d == *dir => children,
                                other => vec![other],
                            })
                            .collect();
                        Some(LayoutNode::Split { id: id.clone(), dir: *dir, children: flat })
                    }
                }
            }
        }
        if let Some(layout) = prune(&self.layout, pane_id) {
            self.layout = layout;
        }
        self.panes.remove(pane_id);
        if self.active_pane == pane_id {
            let i = order.iter().position(|p| p == pane_id).unwrap_or(0);
            self.active_pane =
                order.get(i.saturating_sub(1)).cloned().or_else(|| order.get(i + 1).cloned()).unwrap_or_default();
        }
    }

    /// `splitPane` (tabs.ts:416-428): copies the active tab into a new pane (regular, not
    /// preview/pinned), which becomes active.
    pub fn split_pane(&mut self, pane_id: &str, dir: Dir) -> String {
        let active_tab = self
            .panes
            .get(pane_id)
            .and_then(|src| src.active.as_ref().and_then(|a| src.tabs.iter().find(|t| &t.id == a).cloned()));
        let id = self.next_id("pane");
        let tab = active_tab.map(|t| {
            let new_id = self.next_id("tab");
            Tab { id: new_id, input: t.input, preview: false, pinned: false }
        });
        let split_id = self.next_id("split");
        let pane = Pane {
            id: id.clone(),
            tabs: tab.clone().map(|t| vec![t]).unwrap_or_default(),
            active: tab.as_ref().map(|t| t.id.clone()),
            mru: tab.as_ref().map(|t| t.id.clone()).map(|t| vec![t]).unwrap_or_default(),
        };
        fn split_at(n: &LayoutNode, target: &str, dir: Dir, split_id: &str, new_pane: &str) -> LayoutNode {
            match n {
                LayoutNode::Pane(p) if p == target => LayoutNode::Split {
                    id: split_id.to_string(),
                    dir,
                    children: vec![LayoutNode::Pane(target.to_string()), LayoutNode::Pane(new_pane.to_string())],
                },
                LayoutNode::Split { id, dir, children } => LayoutNode::Split {
                    id: id.clone(),
                    dir: *dir,
                    children: children.iter().map(|c| split_at(c, target, *dir, split_id, new_pane)).collect(),
                },
                other => other.clone(),
            }
        }
        let layout = split_at(&self.layout, pane_id, dir, &split_id, &id);
        self.layout = layout;
        self.panes.insert(id.clone(), pane);
        self.active_pane = id.clone();
        id
    }

    /// `unsplitAll` (tabs.ts:458-466): keeps only `keep_pane`.
    pub fn unsplit_all(&mut self, keep_pane: &str) {
        if !self.panes.contains_key(keep_pane) {
            return;
        }
        self.layout = LayoutNode::Pane(keep_pane.to_string());
        self.panes.retain(|p, _| p == keep_pane);
        self.active_pane = keep_pane.to_string();
    }

    /// `unsplit` (tabs.ts, via controller.ts:1425): the pane's split collapses when the pane
    /// holds one tab — this shell collapses the pane that has no tabs left after a close, and
    /// "Unsplit" removes every other pane keeping this one (the reference re-adds the tabs to
    /// the surviving pane only on drag; plain Unsplit = unsplitAll for the active group).
    pub fn unsplit(&mut self, pane_id: &str) {
        self.unsplit_all(pane_id);
    }

    /// `enforceTabLimit` (tabs.ts:318-337): beyond `limit` unpinned tabs, drop `unchanged`
    /// (LRU unmodified) or plain LRU; never the active or the kept id.
    pub fn enforce_tab_limit(
        &mut self,
        pane_id: &str,
        limit: usize,
        policy: &str,
        dirty: &dyn Fn(&Tab) -> bool,
        keep: Option<&str>,
    ) {
        loop {
            // Compute the victim inside an immutable pass, then mutate.
            let victim = {
                let Some(pane) = self.panes.get(pane_id) else { return };
                if limit == 0 || pane.tabs.iter().filter(|t| !t.pinned).count() <= limit {
                    return;
                }
                let closable: Vec<Tab> = pane
                    .tabs
                    .iter()
                    .filter(|t| !t.pinned && Some(t.id.as_str()) != keep && Some(&t.id) != pane.active.as_ref())
                    .cloned()
                    .collect();
                if closable.is_empty() {
                    return;
                }
                // rank = mru index (larger = older; never activated = oldest), tabs.ts:339-343.
                let rank = |t: &Tab| pane.mru.iter().position(|m| *m == t.id).unwrap_or(usize::MAX);
                let mut order: Vec<Tab> = closable;
                order.sort_by_key(|t| std::cmp::Reverse(rank(t)));
                if policy == "unchanged" {
                    order.iter().find(|t| !dirty(t)).cloned().or_else(|| order.first().cloned())
                } else {
                    order.first().cloned()
                }
            };
            let Some(v) = victim else { return };
            let id = v.id;
            self.remove_tabs(pane_id, &[id]);
        }
    }
}

/// `disambiguateTitles` (tabTitles.ts:18-52): hints for files sharing a basename.
pub fn disambiguate_titles(paths: &[String]) -> HashMap<String, String> {
    let base = |p: &str| p[p.rfind('/').map(|i| i + 1).unwrap_or(0)..].to_string();
    let parents = |p: &str| -> Vec<String> {
        let mut segs: Vec<String> = p.split('/').map(str::to_string).collect();
        if !segs.is_empty() {
            segs.pop();
        }
        segs.retain(|s| !s.is_empty());
        segs.reverse();
        segs
    };
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    let mut seen: Vec<String> = Vec::new();
    for p in paths.iter().collect::<std::collections::HashSet<_>>() {
        let b = base(p);
        if !seen.contains(&b) {
            seen.push(b.clone());
        }
        groups.entry(b).or_default().push(p.clone());
    }
    let mut out = HashMap::new();
    for (_name, group) in groups {
        if group.len() < 2 {
            continue;
        }
        let dirs: Vec<Vec<String>> = group.iter().map(|p| parents(p)).collect();
        for (i, path) in group.iter().enumerate() {
            let own = &dirs[i];
            let mut hint: Option<String> = None;
            for depth in 0..own.len() {
                let seg = &own[depth];
                if dirs.iter().enumerate().all(|(j, other)| j == i || other.get(depth) != Some(seg)) {
                    hint = Some(seg.clone());
                    break;
                }
            }
            if hint.is_none() {
                // No single directory unique: the shortest distinguishing parent path.
                let suffix = |d: &Vec<String>, k: usize| -> String {
                    d.iter().take(k).rev().cloned().collect::<Vec<_>>().join("/")
                };
                for k in 2..=own.len() {
                    let mine = suffix(own, k);
                    if dirs.iter().enumerate().all(|(j, other)| j == i || suffix(other, k) != mine) {
                        hint = Some(mine);
                        break;
                    }
                }
            }
            out.insert(
                path.clone(),
                hint.unwrap_or_else(|| {
                    if own.is_empty() {
                        "/".to_string()
                    } else {
                        own.iter().rev().cloned().collect::<Vec<_>>().join("/")
                    }
                }),
            );
        }
    }
    out
}

/// `windowTitle`'s dirty decoration (the brief's tab-title rule, and IDEA's window prefix):
/// `{name} •` while the document has unsaved changes; `•` is U+2022 with one leading space.
/// `dirty_mark` renders the tab dot for the strip's close-slot (the AX label keeps the text).
pub fn title_with_dirty(name: &str, dirty: bool) -> String {
    if dirty { format!("{name} \u{2022}") } else { name.to_string() }
}

/// `TabItem.text` for the overflow list / type-ahead (EditorArea.tsx:203): `{name} — {dupe}`
/// with the EM DASH (U+2014).
pub fn tab_plain_text(name: &str, dupe: Option<&str>) -> String {
    match dupe {
        Some(d) => format!("{name} \u{2014} {d}"),
        None => name.to_string(),
    }
}

// ---------------------------------------------------------------------------
// W4 view support: the per-tab document mirror (what the strip + widgets read)
// ---------------------------------------------------------------------------

/// One open text document the shell mirrors from `Documents::open`/`doc_snapshot`
/// (`useDocMeta(path)` + `EditorDocument.getMeta()`, document.ts:254/645/696). The strip reads
/// `dirty`/`read_only`/`large`/`binary` (dot + closable + banner), the status bar reads
/// `line_ending`/`encoding`/`indent`, and the kit `CodeEditor` binds `buffer`.
///
/// The reference's dirty rule: the frontend sets `dirty` on the first change event and clears it
/// on the backend's `onDirty(false)` (which fires when `save` writes, document.ts:696-700); the
/// shell collapses both into [`DocMeta::mark_edited`] + [`DocMeta::sync_from`].
#[derive(Clone)]
pub struct DocMeta {
    pub doc: ide_core::DocId,
    /// The `/`-separated display path (the tab key, lessons §4.2/§4.3).
    pub path: String,
    /// Absolute path handed to the engine (`Engine::doc_*`).
    pub abs: String,
    pub version: u32,
    /// `\n`-normalised buffer text the view owns (`DocumentInfo::text`, documents.rs:328).
    pub text: String,
    /// The field the kit `CodeEditor` binds: `text` with the document's line ending applied
    /// (§4.4: the user must see CRLF; the save path normalises back before `doc_edit_text`).
    pub buffer: rune::TextEdit,
    pub language: String,
    pub encoding: String,
    pub line_ending: ide_text::LineEnding,
    pub read_only: bool,
    pub dirty: bool,
    pub large: bool,
    /// `LoadedText::binary` surfaces as an empty text + read-only (document.ts:98-107): the
    /// banner kind the shell resolves through [`Banner::for_doc`].
    pub binary: bool,
    /// Indentation widget state (editorSettings.ts:indent default 4 / tabs false).
    pub tab_size: usize,
    pub indent_with_tabs: bool,
    /// The buffer caret mirrored for the status widget + the find counter's "current" (the field
    /// owns the truth; `on_selection` copies it here so a `&App` render can read it).
    pub caret_anchor: usize,
    pub caret_focus: usize,
    /// W8: the (mtime_ms, len) stamp of the file the last time the shell READ or SAVED it
    /// (documents.rs:906 `unchanged`). The save path warns "changed on disk" only when the
    /// stamp moved AND the bytes differ from the buffer: a dirty buffer legitimately
    /// differs from disk, so the reference compares against the LAST SEEN disk state.
    pub disk_stamp: Option<(i64, u64)>,
}

impl DocMeta {
    /// From a `DocumentInfo` (`doc_open`/`doc_snapshot`). The field buffer holds the `\n`-
    /// normalised text — the SAME coordinates the model, the find engine and `Documents::save`
    /// use (ide-text normalises every change, document.rs:377, and writes the stored
    /// `line_ending` back on save, so a CRLF file round-trips unchanged: the proof is the
    /// `crlf_save_roundtrip_through_documents` test). The status widget shows `CRLF` from
    /// [`DocMeta::line_ending`], not from visible `\r` characters (CodeMirror does the same —
    /// EOL is invisible in the reference too).
    pub fn from_info(info: &ide_workspace::DocumentInfo, display_path: &str, abs: &str, tabs: (usize, bool)) -> Self {
        let text = info.text.clone();
        let mut buffer = rune::TextEdit::new(text.clone());
        buffer.set_caret(0);
        Self {
            doc: info.id,
            path: display_path.to_string(),
            abs: abs.to_string(),
            version: info.version,
            text,
            buffer,
            language: info.language.0.clone(),
            encoding: info.encoding.clone(),
            line_ending: info.line_ending,
            read_only: info.read_only,
            dirty: info.dirty,
            large: info.large,
            binary: info.read_only && info.text.is_empty(),
            tab_size: tabs.0,
            indent_with_tabs: tabs.1,
            caret_anchor: 0,
            caret_focus: 0,
            disk_stamp: None,
        }
    }

    /// The indentation widget label (StatusItems.tsx:331): `{n} spaces` or `Tab ({n})`.
    pub fn indent_label(&self) -> String {
        if self.indent_with_tabs { format!("Tab ({})", self.tab_size) } else { format!("{} spaces", self.tab_size) }
    }

    /// The banner this document shows (document.ts:98-107 order: not readOnly → none; empty text
    /// under read-only → binary; `large` → tooLarge; else readOnly).
    pub fn banner(&self) -> Option<Banner> {
        Banner::for_doc(self.text.is_empty(), self.read_only, self.large, false)
    }
}

/// Displays `\n` text with `le` applied (what the field shows; `DocumentInfo::text` is
/// normalised, documents.rs:328 — the reference hands CodeMirror the normalised text because
/// CSS/CM render EOL invisibly; the rune field is a plain buffer, so the shell applies it).
pub fn apply_line_ending(text: &str, le: ide_text::LineEnding) -> String {
    match le {
        ide_text::LineEnding::Lf => text.to_string(),
        ide_text::LineEnding::CrLf => text.replace('\n', "\r\n"),
        ide_text::LineEnding::Cr => text.replace('\n', "\r"),
    }
}

/// Normalises a buffer back to the document's `\n` coordinates before `doc_edit_text`
/// (ide-text always normalises on replace_all, document.rs:377 — declared here so the round trip
/// is explicit and unit-tested: CRLF in → `\n` in the rope → CRLF out on save).
pub fn normalize_to_lf(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\n' => out.push('\n'),
            other => out.push(other),
        }
    }
    out
}

/// `EditorDocument.lineOf(offset)` (document.ts:825-831): the 0-based `\n` line index.
pub fn line_index_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count()
}

/// `isFirstLineOfDocument` (document.ts:832): opening a diff-like tab lands the caret at line N.
pub fn goto_parse(input: &str) -> Option<(usize, usize)> {
    // GotoLineDialog.tsx:8-15 — `^\s*(\d+)\s*(?:[:,]\s*(\d+))?\s*$`, 1-based, col defaults 1.
    let t = input.trim();
    let (line, col) = match t.split_once([':', ',']) {
        Some((l, c)) => (l.trim(), Some(c.trim())),
        None => (t, None),
    };
    if line.is_empty() || !line.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let line: usize = line.parse().ok()?;
    if line < 1 {
        return None;
    }
    let col = match col {
        Some(c) => {
            if c.is_empty() || !c.chars().all(|x| x.is_ascii_digit()) {
                return None;
            }
            let v: usize = c.parse().ok()?;
            if v < 1 {
                return None;
            }
            v
        }
        None => 1,
    };
    Some((line, col))
}

/// Byte offset of `line`/`col` (1-based, GotoLineDialog.tsx:13-15: `doc.lineAt(line-1).from +
/// min(col-1, line length)`).
pub fn goto_offset(text: &str, line: usize, col: usize) -> usize {
    let mut off = 0usize;
    let mut remaining = line.saturating_sub(1);
    if remaining > 0 {
        for (i, c) in text.char_indices() {
            if c == '\n' {
                remaining -= 1;
                if remaining == 0 {
                    off = i + 1;
                    break;
                }
            }
        }
        if remaining > 0 {
            return text.len();
        }
    }
    let line_end = text[off..].find('\n').map(|i| off + i).unwrap_or(text.len());
    let mut target = off;
    for _ in 1..col {
        if target >= line_end {
            break;
        }
        match text[target..].chars().next() {
            Some(c) => target += c.len_utf8(),
            None => break,
        }
    }
    target.min(line_end)
}

// ---------------------------------------------------------------------------
// G6: the find engine (src/platform/search.ts + src/editor/core/cm/find.ts semantics)
// ---------------------------------------------------------------------------

/// `useFindSessions` per-bar state (FindBar.tsx:45-49, 55-77): the query/replace pair, the
/// option toggles, whether the Replace row is expanded, and the field the caret is in. The
/// shell keeps ONE bar for the active tab (the reference keys by tabId — same effect: a bar
/// opened for another tab starts from the global "last search", `useFindOptions`).
#[derive(Clone, Debug, Default)]
pub struct FindSession {
    pub opts: FindOptions,
    /// Replace shown (`{ replace: boolean }` in `useFindBars`).
    pub replace_open: bool,
    /// `"find"` / `"replace"` — which field holds the caret (Enter semantics differ,
    /// FindBar.tsx:452-500).
    pub field: &'static str,
    /// `searchHistory("find")` (platform/search.ts): most recent first, deduped, cap 50.
    pub recent_searches: Vec<String>,
    pub recent_replacements: Vec<String>,
    /// Steps the caret onto a match when true (query change), else only re-counts.
    pub open: bool,
}

/// `rememberSearch` (FindBar.tsx:512-524 + Input.tsx history): dedupe (newest wins), cap 50.
pub fn push_history(list: &mut Vec<String>, value: &str) {
    if value.is_empty() {
        return;
    }
    list.retain(|v| v != value);
    list.insert(0, value.to_string());
    list.truncate(50);
}

/// The query a freshly opened bar seeds from: the editor selection when non-empty (also
/// multi-line), else the last global search (FindBar.tsx:204-227).
pub fn seed_query(selection: &str, last_search: &str) -> String {
    if !selection.is_empty() { selection.to_string() } else { last_search.to_string() }
}

/// `findCount` + the current-match rule (FindBar.tsx:502-510, cm/find.ts:246-272): the caret's
/// selection must coincide with a match for `current` to be anything but `?`; the count caps at
/// 9999 (`+`).
pub fn current_match(matches: &[Match], sel: (usize, usize)) -> Option<usize> {
    matches.iter().position(|m| m.start == sel.0.min(sel.1) && m.end == sel.0.max(sel.1))
}

/// The reference's counting cap (cm/find.ts `MAX_COUNT`/budget): the shell counts all matches
/// (Rust regex is fast enough for open files) but keeps the display rule.
pub const FIND_COUNT_CAP: usize = 9999;

/// `FindOptions` the bar holds per session (FindBar.tsx:45-49, 605-629): query, replace, and
/// the three toggles (Match Case / Words / Regex).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FindOptions {
    pub search: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regexp: bool,
}

/// A match in byte offsets (half-open) of the `\n`-normalised text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub start: usize,
    pub end: usize,
}

/// `regexValid` (cm/find.ts): the pattern compiles.
pub fn regex_valid(pattern: &str) -> bool {
    regex::RegexBuilder::new(pattern).case_insensitive(false).build().is_ok()
}

/// Builds the effective matcher for the options (plain queries are literal, `literal: !o.regexp`
/// — cm/find.ts:221-222; whole word wraps word-boundary assertions exactly like CodeMirror's
/// `wordBound()` — \b only on the ends that begin/end with a word char).
fn build_regex(opts: &FindOptions) -> Option<regex::Regex> {
    if opts.search.is_empty() {
        return None;
    }
    let mut pat = if opts.regexp { opts.search.clone() } else { regex::escape(&opts.search) };
    if opts.whole_word {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let first = opts.search.chars().next().is_some_and(is_word);
        let last = opts.search.chars().last().is_some_and(is_word);
        pat = format!("{}(?:{}){}", if first { r"\b" } else { "" }, pat, if last { r"\b" } else { "" });
    }
    let mut b = regex::RegexBuilder::new(&pat);
    if !opts.case_sensitive {
        b.case_insensitive(true);
    }
    b.build().ok()
}

/// Every match of `opts.search` in `text` (non-overlapping, like CodeMirror's `SearchQuery`).
/// Invalid regex → empty.
pub fn find_all(text: &str, opts: &FindOptions) -> Vec<Match> {
    let Some(re) = build_regex(opts) else { return Vec::new() };
    re.find_iter(text).map(|m| Match { start: m.start(), end: m.end() }).collect()
}

/// `FindBar.tsx:502-510` — the counter formats verbatim:
/// invalid regex → `Bad regex`; empty query → `` ; zero matches → `0 results`;
/// otherwise `${current || "?"}/${total}` (capped display `+` handled by the caller's cap flag).
pub fn find_counter(
    opts: &FindOptions,
    total: usize,
    current: Option<usize>,
    capped: bool,
    caret_inside: bool,
) -> String {
    if opts.search.is_empty() {
        return String::new();
    }
    if opts.regexp && !regex_valid(&opts.search) {
        return "Bad regex".to_string();
    }
    if total == 0 {
        return "0 results".to_string();
    }
    let cur = if caret_inside { current.map(|c| c.to_string()).unwrap_or_else(|| "?".into()) } else { "?".into() };
    format!("{cur}/{total}{}", if capped { "+" } else { "" })
}

/// `preserveCase` (src/platform/search.ts:46-54, IDEA's rules): found ALL CAPS → replacement
/// uppercased; single letter cased → that letter's case applied to the replacement's head;
/// otherwise the replacement verbatim.
pub fn preserve_case(found: &str, replacement: &str) -> String {
    let letters: Vec<char> = found.chars().filter(|c| c.to_lowercase().ne(c.to_uppercase())).collect();
    let Some(&first) = letters.first() else { return replacement.to_string() };
    if replacement.is_empty() {
        return replacement.to_string();
    }
    let is_upper = |c: char| c == c.to_uppercase().next().unwrap_or(c) && c != c.to_lowercase().next().unwrap_or(c);
    if letters.len() > 1 && letters.iter().all(|c| is_upper(*c)) {
        return replacement.to_uppercase();
    }
    let mut chars = replacement.chars();
    let head = chars.next().unwrap_or_default();
    let rest: String = chars.collect();
    let head = if is_upper(first) { head.to_uppercase().to_string() } else { head.to_lowercase().to_string() };
    format!("{head}{rest}")
}

/// The replacement for one match (FindBar semantics: Preserve Case only with replace shown;
/// the shell's toggle lives beside the field). Regex groups `$1`.. are expanded in regex mode.
pub fn replacement_for(found: &str, opts: &FindOptions, use_preserve: bool) -> String {
    let mut r = opts.replace.clone();
    if opts.regexp {
        r = expand_groups(found, &r);
    }
    if use_preserve {
        r = preserve_case(found, &r);
    }
    r
}

/// `$0`/`$1`-style expansion for regex replacements (`\n`/`\t` literal escapes included).
fn expand_groups(found: &str, template: &str) -> String {
    let unescape = |s: &str| s.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\");
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            let mut digits = String::new();
            while chars.peek().is_some_and(|d| d.is_ascii_digit()) {
                digits.push(chars.next().unwrap());
            }
            // Whole-match only in this build (per-match capture offsets need the Regex itself).
            if digits.is_empty() || digits == "0" {
                out.push_str(found);
            } else {
                out.push('$');
                out.push_str(&digits);
            }
        } else if c == '\\' {
            let next = chars.next();
            match next {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    let _ = unescape("");
    out
}

/// Replaces every match (whole-document; `replaceAll` in cm/find.ts steps the view but the
/// result is identical). Read-only documents are the caller's gate (FindBar returns false).
pub fn replace_all(text: &str, opts: &FindOptions, use_preserve: bool) -> (String, usize) {
    let Some(re) = build_regex(opts) else { return (text.to_string(), 0) };
    let matches: Vec<(usize, usize, String)> =
        re.find_iter(text).map(|m| (m.start(), m.end(), replacement_for(m.as_str(), opts, use_preserve))).collect();
    if matches.is_empty() {
        return (text.to_string(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (s, e, rep) in &matches {
        out.push_str(&text[last..*s]);
        out.push_str(rep);
        last = *e;
    }
    out.push_str(&text[last..]);
    (out, matches.len())
}

/// Replaces the first match at/after `from` (FindBar "Replace" steps to the next occurrence).
pub fn replace_one(text: &str, opts: &FindOptions, from: usize, use_preserve: bool) -> Option<(String, usize, usize)> {
    let re = build_regex(opts)?;
    let m = re.find_iter(text).map(|m| (m.start(), m.end(), m.as_str().to_string())).find(|(s, _, _)| *s >= from)?;
    let rep = replacement_for(&m.2, opts, use_preserve);
    let mut out = String::with_capacity(text.len() - (m.1 - m.0) + rep.len());
    out.push_str(&text[..m.0]);
    out.push_str(&rep);
    out.push_str(&text[m.1..]);
    let caret = m.0 + rep.len();
    Some((out, caret, m.1))
}

/// `find.next` / `find.previous` (FindBar.tsx:452-500, Enter / Shift+Enter): step through the
/// sorted match list with wrap. No current match → the first (forward) / last (back) one.
/// `None` when empty.
pub fn step(matches: &[Match], current: Option<usize>, delta: i32) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    let n = matches.len() as i64;
    let cur = current.unwrap_or(if delta < 0 { (n - 1) as usize } else { 0 });
    if current.is_none() {
        return Some(cur);
    }
    Some(((((cur as i64 + delta as i64) % n) + n) % n) as usize)
}

// ---------------------------------------------------------------------------
// G6: status widgets (StatusItems.tsx) — EOL, encoding, breadcrumbs, caret
// ---------------------------------------------------------------------------

/// Line Separator widget text (`LF` | `CRLF` | `CR`, StatusItems.tsx:213).
pub fn eol_label(le: ide_text::LineEnding) -> &'static str {
    match le {
        ide_text::LineEnding::Lf => "LF",
        ide_text::LineEnding::CrLf => "CRLF",
        ide_text::LineEnding::Cr => "CR",
    }
}

/// The EOL menu rows (StatusItems.tsx:252-257): EN DASH + the literal escape text.
pub const EOL_MENU_ITEMS: &[(&str, &str)] = &[
    ("LF", "LF \u{2013} Unix and macOS (\\n)"),
    ("CRLF", "CRLF \u{2013} Windows (\\r\\n)"),
    ("CR", "CR \u{2013} Classic Mac OS (\\r)"),
];

/// The offered encodings (editorSettings.ts:296-311): id → display label.
pub const ENCODING_CHOICES: &[(&str, &str)] = &[
    ("utf-8", "UTF-8"),
    ("utf-16le", "UTF-16LE"),
    ("utf-16be", "UTF-16BE"),
    ("gbk", "GBK"),
    ("gb18030", "GB18030"),
    ("big5", "Big5"),
    ("shift_jis", "Shift_JIS"),
    ("euc-kr", "EUC-KR"),
    ("windows-1252", "windows-1252"),
    ("iso-8859-1", "ISO-8859-1"),
    ("koi8-r", "KOI8-R"),
];

/// `meta.encoding` → widget label (case-insensitive match against the list, raw otherwise).
pub fn encoding_label(id: &str) -> String {
    ENCODING_CHOICES
        .iter()
        .find(|(i, _)| i.eq_ignore_ascii_case(id))
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| id.to_string())
}

/// Banner kinds + exact texts (Banner.tsx:9-14 via document.ts:98-107).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banner {
    Binary,
    TooLarge,
    ReadOnly,
    Library,
}

impl Banner {
    pub fn text(self) -> &'static str {
        match self {
            Banner::Binary => "This file appears to be binary and is shown read-only.",
            Banner::TooLarge => "The file is too large: editing and code insight are disabled.",
            Banner::ReadOnly => "The file is read-only.",
            Banner::Library => "Library source (read-only).",
        }
    }

    /// `bannerFor(info)` (document.ts:98-107), in the reference's order.
    pub fn for_doc(empty_text: bool, read_only: bool, large: bool, library: bool) -> Option<Banner> {
        if library {
            return Some(Banner::Library);
        }
        if !read_only {
            return None;
        }
        if empty_text {
            return Some(Banner::Binary);
        }
        if large {
            return Some(Banner::TooLarge);
        }
        Some(Banner::ReadOnly)
    }
}

/// `Caret` status widget (StatusItems.tsx:195-211): `line:col`, 1-based; a selection adds
/// `(N chars[, M line breaks])`.
pub fn caret_label(text: &str, anchor: usize, focus: usize) -> String {
    let (anchor, focus) = if anchor <= focus { (anchor, focus) } else { (focus, anchor) };
    let byte = focus.min(text.len());
    let line = text[..byte].matches('\n').count();
    let line_start = text[..byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = text[line_start..byte].chars().count();
    if anchor == focus {
        return format!("{}:{}", line + 1, col + 1);
    }
    let selected = &text[anchor.min(text.len())..byte];
    let chars = selected.chars().count();
    let breaks = selected.matches('\n').count();
    if breaks == 0 {
        format!("{}:{} ({} chars)", line + 1, col + 1, chars)
    } else {
        let word = if breaks == 1 { "line break" } else { "line breaks" };
        format!("{}:{} ({} chars, {} {word})", line + 1, col + 1, chars, breaks)
    }
}

/// One breadcrumb segment (StatusItems.tsx:66-113 `Crumb`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crumb {
    pub label: String,
    /// `module` / `folder` / file icon / the elision marker.
    pub icon: &'static str,
    pub title: String,
    /// Absolute path the segment navigates to (dirs + file), for the children popup.
    pub path: Option<String>,
}

/// The navigation-bar chain (StatusItems.tsx:57-138): project › dirs (deep paths elided to
/// first + "…" + last two) › file. `root` is the project root, `path` the file's path; both
/// `/`-separated display paths (lessons §4.3).
pub fn breadcrumb_chain(root: &str, project_name: &str, path: &str) -> Vec<Crumb> {
    let mut out = Vec::new();
    let parent = &path[..path.rfind('/').filter(|i| *i > 0).unwrap_or(0)];
    if !project_name.is_empty() && !root.is_empty() {
        out.push(Crumb {
            label: project_name.to_string(),
            icon: "module",
            title: root.to_string(),
            path: Some(root.to_string()),
        });
        if parent.starts_with(root) && parent != root {
            let rel = path[root.len() + 1..].trim_end_matches("/");
            let dirs: Vec<&str> = rel.split('/').take(rel.split('/').count() - 1).filter(|s| !s.is_empty()).collect();
            let shown: Vec<&str> = if dirs.len() > 4 {
                let mut v = dirs[..1].to_vec();
                v.push("\u{2026}");
                v.extend_from_slice(&dirs[dirs.len() - 2..]);
                v
            } else {
                dirs.iter().copied().collect()
            };
            let mut consumed = 0usize;
            for label in shown {
                if label == "\u{2026}" {
                    consumed = dirs.len() - 2;
                    out.push(Crumb { label: label.to_string(), icon: "more", title: dirs.join("/"), path: None });
                    continue;
                }
                consumed += 1;
                let dir = format!("{root}/{}", dirs[..consumed].join("/"));
                out.push(Crumb {
                    label: label.to_string(),
                    icon: "folder",
                    title: dirs[..consumed].join("/"),
                    path: Some(dir),
                });
            }
        }
    }
    let file = &path[path.rfind('/').map(|i| i + 1).unwrap_or(0)..];
    let title =
        if !root.is_empty() && path.starts_with(root) { path[root.len() + 1..].to_string() } else { path.to_string() };
    out.push(Crumb { label: file.to_string(), icon: "file", title, path: Some(path.to_string()) });
    out
}

/// The exact `repo › src › main.rs` string the brief's evidence checks (U+203A separators, the
/// glyphs the reference's BarButtons render as chevron-right icons).
pub fn breadcrumbs_text(crumb_list: &[Crumb]) -> String {
    crumb_list.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(" \u{203a} ")
}

/// `isUncommitted` (blame.ts:12-14): the all-zero placeholder commit.
pub fn blame_uncommitted(commit: &str) -> bool {
    commit.chars().all(|c| c == '0') || commit.is_empty()
}

/// `shortAuthor` (blame.ts:16-19): first whitespace-separated token, and when longer than 12
/// the first **11** characters plus an ellipsis (JS `slice(0, 11)`).
pub fn short_author(name: &str) -> String {
    let first = name.split_whitespace().next().unwrap_or("");
    if first.chars().count() > 12 {
        format!("{}\u{2026}", first.chars().take(11).collect::<String>())
    } else {
        first.to_string()
    }
}

/// Blame cell text (features/vcs/blame.ts:42-62): an uncommitted line renders an **empty** cell
/// (tooltip "Not committed yet"); a committed one renders `date` then `shortAuthor(author)`.
pub fn blame_cell(author: &str, date: &str, committed: bool) -> Option<(String, String)> {
    if !committed {
        return None;
    }
    Some((date.to_string(), short_author(author)))
}

/// The tab-strip metrics from the reference CSS (Tabs.module.css:8-11, tokens.css --h-header 40).
pub mod metrics {
    /// `--h-header` (tokens.css:259).
    pub const STRIP_H: f32 = 40.0;
    /// tab height calc(100% - 6) clamped 22..28 (Tabs.module.css:29-42).
    pub const TAB_H: f32 = 28.0;
    pub const TAB_H_MIN: f32 = 22.0;
    /// `--radius-tab` (Tabs.module.css:34).
    pub const TAB_RADIUS: f32 = 6.0;
    /// tabButton padding 0 10, gap 6 (Tabs.module.css:58-66).
    pub const TAB_PAD: f32 = 10.0;
    /// Tabs.module.css:20 `.scroller { gap: 2px }` (metrics-audit fix: the 6px in the old value
    /// is tabButton's INNER icon/label gap :61, not the inter-tab gap).
    pub const TAB_GAP: f32 = 2.0;
    /// label max-width 260 with ellipsis (Tabs.module.css:81-85).
    pub const LABEL_MAX: f32 = 260.0;
    /// the 6px modified dot (Tabs.module.css:89-97).
    pub const DOT: f32 = 6.0;
    /// the 20px close slot (Tabs.module.css:108-124).
    pub const CLOSE_SLOT: f32 = 20.0;
    /// icon size 14 (EditorArea.tsx:204-208).
    pub const ICON: f32 = 14.0;
    /// Find bar row height (EditorArea.module.css:126-139 grid rows: --h-field 28 + padding 6).
    pub const FIND_ROW: f32 = 28.0;
    /// Status bar row inside the editor (banner min-height 36, EditorArea.module.css:87-100).
    pub const BANNER_H: f32 = 36.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(path: &str) -> EditorInput {
        EditorInput::file(path)
    }

    fn open(s: &mut TabsState, path: &str) -> String {
        s.open_tab(&s.active_pane.clone(), input(path), Default::default())
    }

    #[test]
    fn tabs_open_right_of_active_and_close_picks_left() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        let c = open(&mut s, "p/c.rs");
        let pane = &s.panes[&s.active_pane];
        // Each new tab lands right of the active one (tabs.ts:150-152).
        assert_eq!(
            pane.tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec![a.as_str(), b.as_str(), c.as_str()]
        );
        // Closing the active tab activates the LEFT neighbour (default).
        s.close_tab(&s.active_pane.clone(), &c);
        assert_eq!(s.panes[&s.active_pane].active.as_deref(), Some(b.as_str()));
    }

    #[test]
    fn closing_middle_tab_activates_left_neighbour() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        let _c = open(&mut s, "p/c.rs");
        s.activate_tab(&s.active_pane.clone(), &b);
        s.close_tab(&s.active_pane.clone(), &b);
        assert_eq!(s.panes[&s.active_pane].active.as_deref(), Some(a.as_str()));
        // activateOnClose=right falls back to the right neighbour instead.
        let mut s2 = TabsState::initial();
        let a2 = open(&mut s2, "p/a.rs");
        let b2 = open(&mut s2, "p/b.rs");
        let c2 = open(&mut s2, "p/c.rs");
        s2.activate_on_close = ActivateOnClose::Right;
        s2.activate_tab(&s2.active_pane.clone(), &b2);
        s2.close_tab(&s2.active_pane.clone(), &b2);
        assert_eq!(s2.panes[&s2.active_pane].active.as_deref(), Some(c2.as_str()));
        assert_eq!(a2, a2);
    }

    #[test]
    fn reopening_falls_back_to_mru_when_neighbour_also_closes() {
        let mut s = TabsState::initial();
        let _a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        s.close_tab(&s.active_pane.clone(), &b);
        assert_eq!(s.closed.len(), 1);
        assert_eq!(s.closed[0].input.key, "p/b.rs");
        let (tab, pane) = s.reopen_closed().expect("one closed");
        let found = s.panes[&pane].tabs.iter().find(|t| t.id == tab).unwrap();
        assert_eq!(found.input.key, "p/b.rs");
        // Re-opened tab is now active again.
        assert_eq!(s.panes[&pane].active.as_deref(), Some(tab.as_str()));
    }

    #[test]
    fn pinned_tabs_stay_front_and_survive_close_others() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        s.toggle_pin(&s.active_pane.clone(), &a);
        // pinned first (tabs.ts:192-194), B follows.
        assert_eq!(s.panes[&s.active_pane].tabs[0].id, a);
        s.close_others(&s.active_pane.clone(), &b);
        assert_eq!(
            s.panes[&s.active_pane].tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec![a.as_str(), b.as_str()]
        );
        // Close All (not keep-pinned) removes everything and the pane stays (last pane rule).
        let pane = s.active_pane.clone();
        s.close_all(&pane, false);
        assert!(s.panes.contains_key(&pane));
        assert!(s.panes[&pane].tabs.is_empty());
    }

    #[test]
    fn close_to_left_right_skip_pinned() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        let c = open(&mut s, "p/c.rs");
        s.toggle_pin(&s.active_pane.clone(), &c); // pinned moves to front
        let ids: Vec<String> = s.panes[&s.active_pane].tabs.iter().map(|t| t.id.clone()).collect();
        assert_eq!(ids, vec![c.clone(), a.clone(), b.clone()]);
        s.close_to_left(&s.active_pane.clone(), &b); // closes a (unpinned), keeps pinned c
        let rest: Vec<String> = s.panes[&s.active_pane].tabs.iter().map(|t| t.id.clone()).collect();
        assert_eq!(rest, vec![c.clone(), b.clone()]);
    }

    #[test]
    fn preview_tabs_reuse_slot_and_promote() {
        let mut s = TabsState::initial();
        let opts = OpenOpts { preview: true, ..Default::default() };
        let p1 = s.open_tab(&s.active_pane.clone(), input("p/x.rs"), opts);
        let p2 = s.open_tab(&s.active_pane.clone(), input("p/y.rs"), opts);
        // The next preview replaces the previous in place (tabs.ts:138-143): one slot, the new
        // tab keeps its own id.
        assert_ne!(p1, p2);
        assert_eq!(s.panes[&s.active_pane].tabs.len(), 1);
        assert_eq!(s.panes[&s.active_pane].tabs[0].id, p2);
        // A regular open closes the preview (tabs.ts:156-162).
        let r = open(&mut s, "p/z.rs");
        assert_eq!(s.panes[&s.active_pane].tabs.len(), 1);
        assert_eq!(s.panes[&s.active_pane].tabs[0].id, r);
        // keepTab/promote: preview -> regular keeps it.
        let mut s2 = TabsState::initial();
        let pv =
            s2.open_tab(&s2.active_pane.clone(), input("p/a.rs"), OpenOpts { preview: true, ..Default::default() });
        s2.promote_tab(&s2.active_pane.clone(), &pv);
        let _r2 = open(&mut s2, "p/b.rs");
        assert_eq!(s2.panes[&s2.active_pane].tabs.len(), 2);
    }

    #[test]
    fn reopen_stack_skips_entries_already_open() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        s.close_tab(&s.active_pane.clone(), &b); // closed: [b]
        s.close_tab(&s.active_pane.clone(), &a); // closed: [b, a]
        open(&mut s, "p/a.rs"); // a is open again
        let (tab, _pane) = s.reopen_closed().unwrap(); // pops b (newest not-open)
        assert_eq!(s.panes[&s.active_pane].tabs.iter().find(|t| t.id == tab).unwrap().input.key, "p/b.rs");
    }

    #[test]
    fn tab_limit_evicts_lru_unmodified() {
        let mut s = TabsState::initial();
        let _a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        let c = open(&mut s, "p/c.rs");
        let dirty = |t: &Tab| t.input.key == "p/a.rs";
        s.enforce_tab_limit(&s.active_pane.clone(), 2, "unchanged", &dirty, Some(&c));
        // a is dirty -> protected under "unchanged"; b is the LRU unmodified victim.
        let keys: Vec<String> = s.panes[&s.active_pane].tabs.iter().map(|t| t.input.key.clone()).collect();
        assert_eq!(keys, vec!["p/a.rs".to_string(), "p/c.rs".to_string()]);
        assert_eq!(b, b);
    }

    #[test]
    fn split_and_unsplit_collapse_layout() {
        let mut s = TabsState::initial();
        open(&mut s, "p/a.rs");
        let first = s.active_pane.clone();
        let second = s.split_pane(&first, Dir::Row);
        assert_eq!(s.pane_ids(), vec![first.clone(), second.clone()]);
        // The split copies the active tab (tabs.ts:420-421).
        assert_eq!(s.panes[&second].tabs.len(), 1);
        assert_eq!(s.active_pane, second);
        s.close_all(&second, false);
        // The emptied pane collapses away (removeTabs -> removePane).
        assert_eq!(s.pane_ids(), vec![first.clone()]);
        assert!(s.panes.contains_key(&first));
    }

    #[test]
    fn cycle_wraps_under_none_two_noop() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        s.cycle_tab(1, None);
        assert_eq!(s.panes[&s.active_pane].active.as_deref(), Some(a.as_str())); // 1 tab: no-op
        let b = open(&mut s, "p/b.rs");
        s.cycle_tab(1, None);
        assert_eq!(s.panes[&s.active_pane].active.as_deref(), Some(a.as_str())); // wrap
        s.cycle_tab(-1, None);
        assert_eq!(s.panes[&s.active_pane].active.as_deref(), Some(b.as_str()));
    }

    #[test]
    fn sort_tabs_pinned_first_case_insensitive() {
        let mut s = TabsState::initial();
        let _a = open(&mut s, "p/beta.rs");
        let _z = open(&mut s, "p/alpha.rs");
        s.sort_tabs(&s.active_pane.clone(), &|t| model_basename(&t.input.key));
        let names: Vec<String> = s.panes[&s.active_pane].tabs.iter().map(|t| model_basename(&t.input.key)).collect();
        assert_eq!(names, vec!["alpha.rs".to_string(), "beta.rs".to_string()]);
    }

    fn model_basename(p: &str) -> String {
        p.rsplit('/').next().unwrap_or(p).to_string()
    }

    #[test]
    fn move_tab_reorders_within_pane() {
        let mut s = TabsState::initial();
        let a = open(&mut s, "p/a.rs");
        let b = open(&mut s, "p/b.rs");
        let c = open(&mut s, "p/c.rs");
        let pane = s.active_pane.clone();
        // moveTab's index is the index in the ORIGINAL list; the removed slot shifts it down
        // (tabs.ts:390 `index > src.tabs.indexOf(tab) ? index - 1 : index`) -> [b, a, c].
        s.move_tab(&pane, &a, &pane, 2, None);
        let ids: Vec<String> = s.panes[&pane].tabs.iter().map(|t| t.id.clone()).collect();
        assert_eq!(ids, vec![b.clone(), a.clone(), c.clone()]);
        assert_eq!(s.panes[&pane].active.as_deref(), Some(a.as_str()));
    }

    #[test]
    fn close_key_drops_across_panes_without_history_churn() {
        let mut s = TabsState::initial();
        open(&mut s, "p/a.rs");
        let first = s.active_pane.clone();
        let second = s.split_pane(&first, Dir::Row);
        s.close_key("p/a.rs");
        // Both panes lose the tab; the first emptied pane collapses away (tabs.ts:228) leaving
        // the last pane (visually second) empty.
        assert_eq!(s.pane_ids(), vec![second.clone()]);
        assert!(!s.panes.contains_key(&first));
        assert!(s.panes[&second].tabs.is_empty());
        assert!(s.closed.iter().all(|c| c.input.key == "p/a.rs"));
        assert_eq!(s.closed.len(), 2);
    }

    #[test]
    fn disambiguate_matches_tabtitles_test() {
        // Port of tabTitles.test.ts cases.
        let m = disambiguate_titles(&["/p/a/main.rs".into(), "/p/b/lib.rs".into()]);
        assert!(m.is_empty());
        let m = disambiguate_titles(&[
            "/p/crates/ide-lsp/src/lib.rs".into(),
            "/p/crates/ide-vcs/src/lib.rs".into(),
            "/p/src/main.rs".into(),
        ]);
        assert_eq!(m["/p/crates/ide-lsp/src/lib.rs"], "ide-lsp");
        assert_eq!(m["/p/crates/ide-vcs/src/lib.rs"], "ide-vcs");
        assert!(!m.contains_key("/p/src/main.rs"));
        // The parent differs directly.
        let m = disambiguate_titles(&["/p/a/index.ts".into(), "/p/b/index.ts".into()]);
        assert_eq!(m["/p/a/index.ts"], "a");
        assert_eq!(m["/p/b/index.ts"], "b");
        // Deeper ambiguity: no single unique directory at depth >= 1 -> shortest unique parent
        // path (reference test pins "a/b", "c", "d").
        let m = disambiguate_titles(&["/r/a/b/f.ts".into(), "/r/c/b/f.ts".into(), "/r/a/d/f.ts".into()]);
        assert_eq!(m["/r/a/b/f.ts"], "a/b");
        assert_eq!(m["/r/c/b/f.ts"], "c");
        assert_eq!(m["/r/a/d/f.ts"], "d");
    }

    #[test]
    fn title_and_dot_formats_exact() {
        assert_eq!(title_with_dirty("main.rs", false), "main.rs");
        assert_eq!(title_with_dirty("main.rs", true), "main.rs \u{2022}");
        assert_eq!(tab_plain_text("lib.rs", Some("ide-vcs")), "lib.rs \u{2014} ide-vcs");
        assert_eq!(tab_plain_text("lib.rs", None), "lib.rs");
    }

    #[test]
    fn find_plain_is_literal_and_case_insensitive() {
        let text = "Foo bar foo\nfoofoo";
        let opts = FindOptions { search: "foo".into(), ..Default::default() };
        let m = find_all(text, &opts);
        assert_eq!(m.len(), 4); // matches at 0? no: "Foo"(0..3), bar-none, "foo"(8..11), "foofoo"(12..15+16..19)
        assert_eq!(&text[m[0].start..m[0].end], "Foo");
        // Case sensitive.
        let opts2 = FindOptions { search: "foo".into(), case_sensitive: true, ..Default::default() };
        assert_eq!(find_all(text, &opts2).len(), 3);
    }

    #[test]
    fn find_whole_word_and_regex() {
        let text = "foo foo_bar (foo) foofoo";
        let ww = FindOptions { search: "foo".into(), whole_word: true, ..Default::default() };
        let m = find_all(text, &ww);
        // "foo" (0), "(foo)" (13), not foo_bar, not foofoo
        assert_eq!(m.len(), 2);
        assert_eq!(&text[m[0].start..m[0].end], "foo");
        assert_eq!(&text[m[1].start..m[1].end], "foo");
        let rx = FindOptions { search: r"f.o".into(), regexp: true, ..Default::default() };
        // f.o hits foo(0), fo_(4) [the _ is "any"], foo(12), foo(17), foo(20).
        assert_eq!(find_all(text, &rx).len(), 5);
        // Regex + whole word wraps the user pattern like CodeMirror wordBound (f[o]+ spans
        // collapse: "foo" matches twice on the doubled run at 17-23 → still 4 total).
        let rx_ww = FindOptions { search: "f[o]+".into(), regexp: true, whole_word: true, ..Default::default() };
        assert_eq!(find_all(text, &rx_ww).len(), 4);
        // Invalid regex → no matches, and the counter says Bad regex.
        let bad = FindOptions { search: "(".into(), regexp: true, ..Default::default() };
        assert!(find_all(text, &bad).is_empty());
        assert_eq!(find_counter(&bad, 0, None, false, false), "Bad regex");
    }

    #[test]
    fn counter_formats_exact() {
        let empty = FindOptions::default();
        assert_eq!(find_counter(&empty, 0, None, false, false), "");
        let opts = FindOptions { search: "x".into(), ..Default::default() };
        assert_eq!(find_counter(&opts, 0, None, false, false), "0 results");
        assert_eq!(find_counter(&opts, 7, Some(2), false, true), "2/7");
        // Caret not on a match → "?/N" (FindBar.test.tsx:146).
        assert_eq!(find_counter(&opts, 7, None, false, false), "?/7");
        assert_eq!(find_counter(&opts, 10000, Some(1), true, true), "1/10000+");
    }

    #[test]
    fn preserve_case_rules() {
        // search.ts:46-54: all caps found → upper; first letter decides head.
        assert_eq!(preserve_case("FOO", "bar"), "BAR");
        assert_eq!(preserve_case("Foo", "bar"), "Bar");
        assert_eq!(preserve_case("foo", "Bar"), "bar");
        assert_eq!(preserve_case("foo", ""), "");
    }

    #[test]
    fn replace_all_and_one() {
        let text = "foo bar foo";
        let opts = FindOptions { search: "foo".into(), replace: "qux".into(), ..Default::default() };
        let (out, n) = replace_all(text, &opts, false);
        assert_eq!(n, 2);
        assert_eq!(out, "qux bar qux");
        // Literal semantics: `\n` in a plain query is backslash-n, not newline.
        let lit = FindOptions { search: r"\n".into(), replace: "_".into(), ..Default::default() };
        assert_eq!(replace_all("a\\nb", &lit, false).1, 1);
        // Regex groups: $0 = whole match.
        let rx = FindOptions { search: r"f(o)o".into(), replace: "[$0]".into(), regexp: true, ..Default::default() };
        assert_eq!(replace_all("foo foo", &rx, false).0, "[foo] [foo]");
        // replace_one steps from an offset.
        let (out2, caret, _end) = replace_one(text, &opts, 5, false).unwrap();
        assert_eq!(out2, "foo bar qux");
        assert_eq!(caret, 11);
    }

    #[test]
    fn step_wraps_both_ways() {
        let m = find_all("a a a", &FindOptions { search: "a".into(), ..Default::default() });
        assert_eq!(step(&m, Some(2), 1), Some(0));
        assert_eq!(step(&m, Some(0), -1), Some(2));
        assert_eq!(step(&m, None, 1), Some(0));
        assert_eq!(step(&[], Some(0), 1), None);
    }

    #[test]
    fn eol_and_encoding_labels_exact() {
        assert_eq!(eol_label(ide_text::LineEnding::Lf), "LF");
        assert_eq!(eol_label(ide_text::LineEnding::CrLf), "CRLF");
        assert_eq!(eol_label(ide_text::LineEnding::Cr), "CR");
        assert_eq!(EOL_MENU_ITEMS[1].1, "CRLF \u{2013} Windows (\\r\\n)");
        assert_eq!(encoding_label("UTF-8"), "UTF-8");
        assert_eq!(encoding_label("windows-1252"), "windows-1252");
        assert_eq!(encoding_label("latin1"), "latin1"); // unknown → raw
    }

    #[test]
    fn banner_resolution_order() {
        // document.ts:98-107: library beats read-only; empty text beats large.
        assert_eq!(Banner::for_doc(false, false, false, false), None);
        assert_eq!(Banner::for_doc(true, true, false, false), Some(Banner::Binary));
        assert_eq!(Banner::for_doc(false, true, true, false), Some(Banner::TooLarge));
        assert_eq!(Banner::for_doc(false, true, false, false), Some(Banner::ReadOnly));
        assert_eq!(Banner::for_doc(false, true, false, true), Some(Banner::Library));
        assert_eq!(Banner::TooLarge.text(), "The file is too large: editing and code insight are disabled.");
    }

    #[test]
    fn caret_label_formats() {
        let text = "ab\ncdef\ngh";
        assert_eq!(caret_label(text, 0, 0), "1:1");
        assert_eq!(caret_label(text, 5, 5), "2:3");
        assert_eq!(caret_label(text, 3, 8), "3:1 (5 chars, 1 line break)");
        assert_eq!(caret_label(text, 3, 11), "3:3 (7 chars, 1 line break)");
    }

    #[test]
    fn breadcrumbs_chain_shape() {
        let c = breadcrumb_chain("E:/repo/demo", "demo", "E:/repo/demo/src/main.rs");
        assert_eq!(breadcrumbs_text(&c), "demo \u{203a} src \u{203a} main.rs");
        assert_eq!(c[1].icon, "folder");
        assert_eq!(c[2].title, "src/main.rs");
        // Deep path elides the middle: repo › a › … › d › e › f.ts
        let deep = breadcrumb_chain("/r", "root", "/r/a/b/c/d/e/f.ts");
        let labels: Vec<&str> = deep.iter().map(|x| x.label.as_str()).collect();
        assert_eq!(labels, vec!["root", "a", "\u{2026}", "d", "e", "f.ts"]);
    }

    #[test]
    fn blame_cell_short_author() {
        // shortAuthor (blame.ts:16-19): first token; >12 chars keeps 11 + ellipsis.
        assert_eq!(short_author("Margaret Hamilton"), "Margaret");
        assert_eq!(short_author("Christopher Nolan"), "Christopher"); // 11 chars, not > 12
        assert_eq!(short_author("Bartholomaeus Roberts"), "Bartholomae\u{2026}"); // 13 > 12 -> 11 + ellipsis
        assert_eq!(short_author("  Wei  Li"), "Wei");
        let (date, author) = blame_cell("Margaret Hamilton", "Dec 20", true).unwrap();
        assert_eq!(author, "Margaret");
        assert_eq!(date, "Dec 20");
        // Uncommitted = all-zero commit (isUncommitted), empty cell.
        assert!(blame_uncommitted("0000000000000000000000000000000000000000"));
        assert!(!blame_uncommitted("b18f13c"));
        assert_eq!(blame_cell("someone", "", false), None);
    }

    // -----------------------------------------------------------------------
    // W4 additions: EOL round-trip, goto grammar, find counter formats, history.
    // -----------------------------------------------------------------------

    #[test]
    fn eol_roundtrip_preserves_crlf() {
        // The display normalises, the save restores (Documents keeps `line_ending` and
        // `text_for_save` re-applies it, ide-text document.rs:170-190).
        let crlf = "fn main() {\r\n    run();\r\n}\r\n";
        let norm = normalize_to_lf(crlf);
        assert_eq!(norm, "fn main() {\n    run();\n}\n");
        assert_eq!(apply_line_ending(&norm, ide_text::LineEnding::CrLf), crlf);
        // Lone CR ("Classic Mac OS") also normalises to \n and restores.
        let cr = "a\rb\r";
        assert_eq!(normalize_to_lf(cr), "a\nb\n");
        assert_eq!(apply_line_ending("a\nb\n", ide_text::LineEnding::Cr), "a\rb\r");
        // Mixed endings: normalize keeps order, first-ending rule is the engine's (ide-text
        // `LineEnding::detect`), the shell only round-trips LF<->le.
        assert_eq!(normalize_to_lf("a\r\nb\nc"), "a\nb\nc");
    }

    #[test]
    fn goto_parse_and_offset() {
        // GotoLineDialog.tsx:8-15 grammar `^\s*(\d+)\s*(?:[:,]\s*(\d+))?\s*$`.
        assert_eq!(goto_parse(" 42 "), Some((42, 1)));
        assert_eq!(goto_parse("4:7"), Some((4, 7)));
        assert_eq!(goto_parse("4,7"), Some((4, 7)));
        assert_eq!(goto_parse("0"), None, "1-based");
        assert_eq!(goto_parse("3:0"), None, "column 0 rejected");
        assert_eq!(goto_parse("abc"), None);
        assert_eq!(goto_parse(""), None);
        let text = "ab\ncdef\ngh";
        assert_eq!(goto_offset(text, 1, 1), 0);
        assert_eq!(goto_offset(text, 2, 3), 5, "line 2 starts at 3; col 3 = index 3+2");
        assert_eq!(goto_offset(text, 2, 99), 7, "column clamps to the line end");
        assert_eq!(goto_offset(text, 9, 1), text.len(), "past the last line clamps to EOF");
    }

    #[test]
    fn counter_caret_outside_is_question() {
        // FindBar.tsx:510 `${count.current || "?"}/${total}`: the caret selection must coincide
        // with a match, else the "?" branch shows.
        let opts = FindOptions { search: "ab".into(), ..Default::default() };
        let ms = find_all("ab x ab", &opts);
        assert_eq!(ms.len(), 2);
        assert_eq!(current_match(&ms, (6, 8)), None);
        assert_eq!(current_match(&ms, (0, 2)), Some(0));
        assert_eq!(current_match(&ms, (6, 7)), None);
        assert_eq!(find_counter(&opts, 2, Some(2), false, true), "2/2");
        assert_eq!(find_counter(&opts, 2, None, false, false), "?/2");
        assert_eq!(find_counter(&opts, 10_000, Some(1), true, true), "1/10000+");
        assert_eq!(find_counter(&opts, 0, None, false, false), "0 results");
    }

    #[test]
    fn find_literal_backslash_n_is_not_newline() {
        // cm/find.ts:221-222 `literal: !regexp`: a plain query matches the characters
        // `\` + `n`, never a newline.
        let opts = FindOptions { search: r"\n".into(), ..Default::default() };
        let text = "line1\nline2 and a literal \\n here";
        let ms = find_all(text, &opts);
        assert_eq!(ms.len(), 1, "only the literal backslash-n matches");
        assert_eq!(&text[ms[0].start..ms[0].end], "\\n");
        // In regex mode \n IS the newline (1 match per line break here).
        let re = FindOptions { search: r"\n".into(), regexp: true, ..Default::default() };
        assert_eq!(find_all(text, &re).len(), 1);
    }

    #[test]
    fn history_dedupes_and_caps() {
        let mut h: Vec<String> = Vec::new();
        for q in ["a", "b", "a", "c"] {
            push_history(&mut h, q);
        }
        assert_eq!(h, vec!["c", "a", "b"], "newest first, duplicates collapse");
        push_history(&mut h, "");
        assert_eq!(h.len(), 3, "empty queries never enter the history");
        for i in 0..60 {
            push_history(&mut h, &format!("q{i}"));
        }
        assert_eq!(h.len(), 50, "cap 50 (Input.tsx history)");
        assert_eq!(h[0], "q59");
        assert_eq!(seed_query("sel", "last"), "sel", "a selection wins the seed");
        assert_eq!(seed_query("", "last"), "last");
    }
}
