// @author: yangtaiwei
//! Reading the working tree, the change list's selection and its view options.
//!
//! These are `impl App` blocks; the state itself lives in `app`.

use std::path::Path;

use opencode_code_view::diff::DiffDocState;
use rune_kit::diff::DiffMode;

use crate::app::{App, DiffSource};
use crate::git::{Change, Open};

use opencode_code_view::data::parse_diff_entry;

impl App {
    pub fn open_repository(path: &Path) -> Self {
        let mut app = App { open: Open::discover(path), ..App::default() };
        if let Some(open) = &app.open {
            app.history = crate::history::load(&open.root);
        }
        app.refresh();
        app.load_tree();
        app
    }

    /// Reads the tree's root, and drops any directory it had cached: a refresh may have created
    /// or removed files.
    pub fn load_tree(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        self.tree.invalidate();
        if let Err(e) = self.tree.load(&open.root) {
            self.fail(e);
        }
    }

    /// Opens or closes a folder in the tree.
    pub fn toggle_tree(&mut self, rel: String) {
        let Some(open) = &self.open else {
            return;
        };
        let root = open.root.clone();
        if let Err(e) = self.tree.toggle(&rel, &root) {
            self.fail(e);
        }
    }

    pub fn open_tree_menu(&mut self, point: rune::PointerPress) {
        self.tree_menu = Some(point);
    }

    pub fn clear_tree_menu(&mut self) {
        self.tree_menu = None;
    }

    /// Focuses a tree row. A file's diff is read for the pane; a folder's is not, so the pane
    /// keeps whatever it was showing rather than blanking.
    pub fn select_tree(&mut self, rel: Option<String>) {
        self.tree_selected = rel.clone();
        self.diff_source = DiffSource::Tree;
        let Some(rel) = rel else {
            self.tree_diff = DiffDocState::new(Vec::new());
            return;
        };
        let (Some(open), Some(node)) = (&self.open, self.tree.node(&rel)) else {
            return;
        };
        if node.dir {
            return;
        }
        // The file's diff against HEAD, so an unchanged file shows "no changes" rather than the
        // last file's content. `diff_text` takes a repository-relative path.
        let patch = open.repo.diff_text(&open.root.join(&rel), false, encoding_rs::UTF_8).unwrap_or_default();
        self.tree_diff = if patch.trim().is_empty() {
            DiffDocState::new(Vec::new())
        } else {
            let entry = serde_json::json!([{ "file": rel, "status": "modified", "patch": patch }]);
            let files: Vec<_> = entry.as_array().unwrap().iter().filter_map(parse_diff_entry).collect();
            let mut doc = DiffDocState::new(files);
            doc.set_mode(if self.diff_split { DiffMode::Split } else { DiffMode::Unified });
            doc.set_wrap(self.diff_wrap);
            doc
        };
    }

    pub fn toggle_tree_visible(&mut self) {
        self.tree_visible = !self.tree_visible;
    }

    /// Creates an empty file under the selected folder (or beside the selected file) and focuses
    /// it, as IDEA's New File does.
    pub fn new_file(&mut self, name: &str) {
        let Some(dir) = self.tree_target_dir() else {
            return;
        };
        let path = dir.join(name);
        match ide_vfs::create_file(&path) {
            Ok(()) => {
                self.load_tree();
                let rel = self.rel_of(&path);
                self.tree_selected = Some(rel);
                self.say(format!("Created {name}"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn new_folder(&mut self, name: &str) {
        let Some(dir) = self.tree_target_dir() else {
            return;
        };
        let path = dir.join(name);
        match ide_vfs::create_dir(&path) {
            Ok(()) => {
                self.load_tree();
                self.say(format!("Created {name}"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Renames the tree's focused file to `name`, in the same folder.
    pub fn rename_tree_entry(&mut self, name: &str) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(rel) = self.tree_selected.clone() else {
            return;
        };
        let from = open.root.join(&rel);
        let Some(parent) = from.parent() else {
            return;
        };
        let to = parent.join(name);
        match ide_vfs::rename(&from, &to) {
            Ok(()) => {
                self.load_tree();
                self.tree_selected = Some(self.rel_of(&to));
                self.say(format!("Renamed to {name}"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Deletes the tree's focused entry through the OS trash, as IDEA's safe delete does.
    pub fn delete_tree_entry(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(rel) = self.tree_selected.clone() else {
            return;
        };
        let path = open.root.join(&rel);
        match ide_vfs::delete(&path) {
            Ok(()) => {
                self.tree_selected = None;
                self.load_tree();
                self.refresh();
                self.say(format!("Deleted {rel}"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// The folder a new entry goes in: the focused folder, or the focused file's parent, or the
    /// repository root when nothing is focused.
    fn tree_target_dir(&self) -> Option<std::path::PathBuf> {
        let open = self.open.as_ref()?;
        let Some(rel) = &self.tree_selected else {
            return Some(open.root.clone());
        };
        let path = open.root.join(rel);
        if path.is_dir() { Some(path) } else { path.parent().map(std::path::Path::to_path_buf) }
    }

    /// A path relative to the repository root, with `/` separators.
    fn rel_of(&self, path: &Path) -> String {
        let Some(open) = &self.open else {
            return String::new();
        };
        path.strip_prefix(&open.root).unwrap_or(path).to_string_lossy().replace('\\', "/")
    }

    /// The window's title text: the project's whole path, or just its folder name when
    /// Appearance › "Show full path in title" is off — the default, because a title bar is
    /// narrow and the folder name is what tells two projects apart.
    pub fn root_label(&self) -> String {
        let Some(open) = &self.open else {
            return String::from("no repository");
        };
        let full = self.settings.as_ref().is_none_or(|s| s.appearance.full_path_in_title);
        if full {
            return open.root.display().to_string();
        }
        open.root.file_name().map_or_else(|| open.root.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// Re-reads the status, keeping the selection on the same file when it is still changed.
    pub fn refresh(&mut self) {
        let Some(open) = &self.open else {
            self.changes.clear();
            self.diffs.clear();
            self.staged_diffs.clear();
            return;
        };
        let previous = self.changes.get(self.selected).map(|c| c.rel.clone());
        let changes = open.changes();
        let (split, wrap) = (self.diff_split, self.diff_wrap);
        self.diffs = changes.iter().map(|c| diff_state(open, c, false, split, wrap)).collect();
        if self.diffs.is_empty() {
            // `DiffViewer` wants a reference to a document, and the view indexes by the focused
            // row; one empty document keeps that index valid with no changes at all.
            self.diffs.push(DiffDocState::new(Vec::new()));
        }
        // Only ask git for the staged side when there is one; an unstaged file gets an empty
        // document rather than a wasted `git diff --cached`.
        self.staged_diffs = changes
            .iter()
            .map(|c| if c.staged { diff_state(open, c, true, split, wrap) } else { DiffDocState::new(Vec::new()) })
            .collect();
        if self.staged_diffs.is_empty() {
            self.staged_diffs.push(DiffDocState::new(Vec::new()));
        }
        self.selected = previous
            .and_then(|rel| changes.iter().position(|c| c.rel == rel))
            .unwrap_or_else(|| self.selected.min(changes.len().saturating_sub(1)));
        self.changes = changes;
        self.branches = crate::branches::read(&open.repo);
        self.worktrees = crate::worktrees::read(&open.repo);
        self.shelves = crate::shelf::read(&open.root);
        self.merging = crate::merge::in_progress(&open.repo);
        // Rows moved as files changed; keep the focus on a row that still exists.
        self.selection.clear();
        if !self.changes.is_empty() {
            self.selection.insert(self.selected);
            self.anchor = self.selected;
        }
        self.read_in_progress();
        self.reload_stashes();
        self.reload_changelists();
    }

    /// A row click: plain replaces the selection, ⇧ takes the range from the anchor, ⌘ toggles
    /// the one row, as IDEA's change list does.
    pub fn click(&mut self, i: usize, shift: bool, cmd: bool) {
        // A press in the change list takes the diff pane back from the tree.
        self.diff_source = DiffSource::Changes;
        if shift {
            let (from, to) = (self.anchor.min(i), self.anchor.max(i));
            self.selection = (from..=to).collect();
        } else if cmd {
            if !self.selection.remove(&i) {
                self.selection.insert(i);
            }
            self.anchor = i;
        } else {
            self.selection.clear();
            self.selection.insert(i);
            self.anchor = i;
        }
        self.selected = i;
    }

    /// Every row the user picked, in list order.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.selection.iter().copied().filter(|&i| i < self.changes.len()).collect()
    }

    pub fn is_selected(&self, i: usize) -> bool {
        self.selection.contains(&i)
    }

    /// Keyboard movement collapses the selection to the row it lands on, as a plain click does.
    pub fn move_selection(&mut self, delta: isize) {
        if self.changes.is_empty() {
            return;
        }
        let last = self.changes.len() - 1;
        let next = (self.selected as isize + delta).clamp(0, last as isize) as usize;
        self.click(next, false, false);
    }

    pub fn toggle_included(&mut self, i: usize) {
        if let Some(change) = self.changes.get_mut(i) {
            change.included = !change.included;
        }
    }

    /// The rows the next commit carries.
    pub fn included(&self) -> Vec<&Change> {
        self.changes.iter().filter(|c| c.included).collect()
    }

    pub fn included_count(&self) -> usize {
        self.changes.iter().filter(|c| c.included).count()
    }

    /// Selects every changed file, as IDEA's Select All does.
    pub fn select_all(&mut self) {
        self.selection = (0..self.changes.len()).collect();
    }

    /// Folds or unfolds a heading: a group, or a folder when Group by Directory is on.
    pub fn toggle(&mut self, key: crate::groups::FoldKey) {
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
    }

    /// A group heading's checkbox: sets every file of the group to `included`.
    pub fn set_included(&mut self, rows: &[usize], included: bool) {
        for &i in rows {
            if let Some(change) = self.changes.get_mut(i) {
                change.included = included;
            }
        }
    }

    /// The rows the View Options menu toggles.
    pub fn toggle_by_directory(&mut self) {
        self.options.by_directory = !self.options.by_directory;
        // Folder folds belong to the old shape; start the new one unfolded.
        self.folded.retain(|k| matches!(k, crate::groups::FoldKey::Group(_)));
    }

    pub fn toggle_by_staging(&mut self) {
        self.options.by_staging = !self.options.by_staging;
        self.folded.retain(|k| matches!(k, crate::groups::FoldKey::Group(_)));
    }

    /// The list's rows, built fresh from the state the view draws.
    pub fn rows(&self) -> Vec<crate::groups::Row> {
        crate::groups::rows(&self.changes, self.options, &self.folded)
    }

    /// Switches every diff between one column and side by side.
    ///
    /// `DiffDocState` carries the mode itself, so the documents are walked rather than the
    /// viewer being configured per frame.
    pub fn toggle_diff_split(&mut self) {
        self.diff_split = !self.diff_split;
        self.apply_diff_options();
    }

    pub fn toggle_diff_wrap(&mut self) {
        self.diff_wrap = !self.diff_wrap;
        self.apply_diff_options();
    }

    fn apply_diff_options(&mut self) {
        let mode = if self.diff_split { DiffMode::Split } else { DiffMode::Unified };
        for doc in self.diffs.iter_mut().chain(self.staged_diffs.iter_mut()) {
            doc.set_mode(mode);
            doc.set_wrap(self.diff_wrap);
        }
        if let Some(details) = &mut self.log_details {
            details.diff.set_mode(mode);
            details.diff.set_wrap(self.diff_wrap);
        }
    }

    /// The selected files' absolute paths, one per line, for the menu's Copy Path.
    pub fn selected_paths_text(&self) -> String {
        self.selected_rows()
            .iter()
            .filter_map(|&i| self.changes.get(i))
            .map(|c| c.path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A conflicted row, for the menu to know whether to offer the accept items.
    pub fn focused_conflict(&self) -> Option<String> {
        self.changes.get(self.selected).filter(|c| c.mark == '!').map(|c| c.rel.clone())
    }

    /// Which list of documents the pane reads: the staged side, or the working-tree side.
    fn side_diffs(&self) -> &[DiffDocState] {
        if self.diff_side == Some(true) { &self.staged_diffs } else { &self.diffs }
    }

    fn side_diffs_mut(&mut self) -> &mut [DiffDocState] {
        if self.diff_side == Some(true) { &mut self.staged_diffs } else { &mut self.diffs }
    }

    /// The diff the pane shows: the tree's file when the tree has the focus, else the change
    /// list's row.
    pub fn shown_diff(&self) -> &DiffDocState {
        match self.diff_source {
            DiffSource::Tree => &self.tree_diff,
            DiffSource::Changes => self.current_diff(),
        }
    }

    pub fn shown_diff_mut(&mut self) -> &mut DiffDocState {
        match self.diff_source {
            DiffSource::Tree => &mut self.tree_diff,
            DiffSource::Changes => self.current_diff_mut(),
        }
    }

    /// The diff the pane shows. Both document lists are kept non-empty (see `refresh`), so the
    /// focused row always has an entry.
    pub fn current_diff(&self) -> &DiffDocState {
        let i = self.selected.min(self.side_diffs().len() - 1);
        &self.side_diffs()[i]
    }

    /// The mutable handle `DiffViewer` needs for its own scroll and selection state.
    pub fn current_diff_mut(&mut self) -> &mut DiffDocState {
        let i = self.selected.min(self.side_diffs_mut().len() - 1);
        &mut self.side_diffs_mut()[i]
    }
    /// Moves a file into `folder`, which is what dragging a row onto another asks for.
    ///
    /// `ide-vfs::rename` is the operation: it checks the destination first, so a move onto an
    /// existing name is refused rather than silently replacing a file.
    pub fn move_tree_entry(&mut self, path: String, folder: String) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(target) = crate::tree::move_target(&path, &folder) else {
            return;
        };
        let from = open.root.join(&path);
        let to = open.root.join(&target);
        match ide_vfs::rename(&from, &to) {
            Ok(()) => {
                self.tree_selected = Some(target.clone());
                self.load_tree();
                self.refresh();
                self.say(format!("Moved {path} to {target}"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }
    /// Opens a file in the editor pane.
    ///
    /// The tab switches even when the read fails, so the reason lands where the file would have
    /// been rather than in a notification that scrolls away.
    pub fn open_editor(&mut self, rel: String) {
        let Some(open) = &self.open else {
            return;
        };
        let path = open.root.join(&rel);
        self.show_tab(crate::app::Tab::Editor);
        // Already open: bring it forward without reading the file again, which would throw away
        // the edits in the tab that is already there.
        if self.tabs.all().iter().any(|d| d.path == path) {
            if let Some(index) = self.tabs.all().iter().position(|d| d.path == path) {
                self.tabs.select(index);
            }
            return;
        }
        match crate::editor::read(&path, rel) {
            Ok(mut doc) => {
                // The colours come from the theme, which the read does not know about; the marks
                // are applied here so the field opens already coloured.
                let theme = crate::theme::Theme::for_setting(
                    self.settings.as_ref().map(|s| s.appearance.theme.as_str()),
                );
                if let Some((_, lang)) = crate::editor::language_of(&doc.path) {
                    let look = crate::views::editor::colours(&theme);
                    let marks = crate::editor::colour_marks(
                        &doc.model.text,
                        lang,
                        &look,
                        crate::views::editor::body(&theme),
                    );
                    doc.model = rune_edit::TextEdit::from_parts(doc.model.text.clone(), marks, Vec::new());
                }
                self.say(format!("Opened {}", doc.rel));
                self.tabs.open(doc);
            }
            Err(e) => {
                self.tabs = crate::tabs::Tabs::new();
                self.fail(e);
            }
        }
    }

    /// Writes the document back to disk.
    ///
    /// The text the model holds is what is written, not the text the file had: the model is the
    /// editor's truth, and a save that wrote anything else would silently discard the edit.
    pub fn save_editor(&mut self) {
        let Some(doc) = self.tabs.active() else {
            return;
        };
        let text = doc.model.text.clone();
        let path = doc.path.clone();
        match std::fs::write(&path, &text) {
            Ok(()) => {
                if let Some(doc) = self.tabs.active_mut() {
                    doc.dirty = false;
                }
                self.refresh();
                self.say(format!("Saved {}", path.display()));
            }
            Err(e) => self.fail(format!("{}: {e}", path.display())),
        }
    }

    /// Brings one tab in front.
    pub fn select_tab(&mut self, index: usize) {
        self.tabs.select(index);
    }

    /// Closes one tab. A tab with unsaved changes closes anyway and says so: the shell has no
    /// confirm-dialog framework, and a silent close is the one outcome a person cannot undo.
    pub fn close_tab(&mut self, index: usize) {
        let name = self.tabs.all().get(index).map(|d| d.rel.clone());
        let dirty = self.tabs.close(index);
        if let (true, Some(name)) = (dirty, name) {
            self.say(format!("Closed {name} with unsaved changes"));
        }
    }

}

/// `ide-vcs` already prints git's own patch format (`--src-prefix=a/ --dst-prefix=b/`), which
/// is exactly what the viewer's parser reads, so nothing is translated here.
pub(crate) fn diff_state(open: &Open, change: &Change, staged: bool, split: bool, wrap: bool) -> DiffDocState {
    let patch = open.diff_of(change, staged);
    if patch.trim().is_empty() {
        return DiffDocState::new(Vec::new());
    }
    let entry = serde_json::json!([{ "file": change.rel, "status": "modified", "patch": patch }]);
    let files: Vec<_> = entry.as_array().unwrap().iter().filter_map(parse_diff_entry).collect();
    let mut doc = DiffDocState::new(files);
    doc.set_mode(if split { DiffMode::Split } else { DiffMode::Unified });
    doc.set_wrap(wrap);
    doc
}

impl App {
    /// Opens the hunk picker for the focused file: IDEA's "Stage Hunk".
    pub fn open_hunks(&mut self) {
        self.hunks = None;
        self.hunks_error = None;
        let (Some(open), Some(change)) = (&self.open, self.changes.get(self.selected)) else {
            return;
        };
        let rel = change.rel.clone();
        match crate::hunks::read(&open.repo, &rel) {
            Ok(hunks) => self.hunks = Some((rel, hunks)),
            Err(e) => self.hunks_error = Some(e),
        }
    }

    pub fn close_hunks(&mut self) {
        self.hunks = None;
        self.hunks_error = None;
    }

    pub fn toggle_hunk(&mut self, index: usize) {
        if let Some((_, hunks)) = &mut self.hunks
            && let Some(h) = hunks.get_mut(index)
        {
            h.selected = !h.selected;
        }
    }

    /// Stages the picked hunks of the open file and closes the picker.
    pub fn stage_picked_hunks(&mut self) {
        let Some((rel, hunks)) = &self.hunks else {
            return;
        };
        let Some(open) = &self.open else {
            return;
        };
        match crate::hunks::stage_picked(&open.repo, rel, hunks) {
            Ok(0) => self.hunks_error = Some(String::from("Select at least one block")),
            Ok(n) => {
                self.say(format!("Staged {n} block{}", if n == 1 { "" } else { "s" }));
                self.hunks = None;
                self.refresh();
            }
            Err(e) => self.hunks_error = Some(e),
        }
    }
    /// Copies files dropped onto the tree into the folder the drop landed on.
    ///
    /// A drop is a request to put these files here, so the repository's own copy is used rather
    /// than a move: dragging from elsewhere on the disk should not take the file away from where
    /// it was. A name already taken gets a number, because a drop that silently replaced a file
    /// would lose work nobody agreed to lose.
    pub fn drop_files(&mut self, files: &[std::path::PathBuf], folder: &str) {
        let Some(open) = &self.open else {
            return;
        };
        let base = if folder.is_empty() { open.root.clone() } else { open.root.join(folder) };
        if !base.is_dir() {
            self.fail(format!("{} is not a folder", base.display()));
            return;
        }
        let mut copied = 0usize;
        let mut failures = Vec::new();
        for file in files {
            let Some(name) = file.file_name() else {
                continue;
            };
            let target = base.join(crate::tree::unique_name(&base, &name.to_string_lossy()));
            match ide_vfs::copy(file, &target) {
                Ok(()) => copied += 1,
                Err(e) => failures.push(format!("{}: {e}", file.display())),
            }
        }
        self.load_tree();
        if !failures.is_empty() {
            self.fail(failures.join("; "));
        }
        if copied > 0 {
            self.say(format!(
                "Copied {copied} file{} into {}",
                if copied == 1 { "" } else { "s" },
                if folder.is_empty() { "the repository root" } else { folder }
            ));
        }
    }
}
#[cfg(test)]
mod tests {
    use crate::app::{App, DiffSource};

    /// A press in one list takes the diff pane from the other: otherwise the pane could show a
    /// file the focused list says nothing about.
    #[test]
    fn the_two_lists_own_the_pane_in_turn() {
        let mut app = App::default();
        assert_eq!(app.diff_source, DiffSource::Changes, "the change list starts with it");

        app.select_tree(Some(String::from("a.txt")));
        assert_eq!(app.diff_source, DiffSource::Tree);

        app.click(0, false, false);
        assert_eq!(app.diff_source, DiffSource::Changes);
    }

    /// Selecting nothing in the tree empties the pane rather than leaving the last file on screen.
    #[test]
    fn clearing_the_tree_selection_empties_its_diff() {
        let mut app = App::default();
        app.select_tree(Some(String::from("a.txt")));
        app.select_tree(None);
        assert!(app.tree_diff.files().is_empty());
    }
}
