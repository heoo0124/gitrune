// @author: yangtaiwei
//! The open documents, as tabs.
//!
//! One file at a time was enough to prove the editor works; people read two files against each
//! other, so the pane keeps a list and one of them is in front. Everything an editor's tab strip
//! needs to be useful is here: which one is showing, which have unsaved changes, and what
//! closing one does to the others.

use crate::editor::Document;

/// The open documents.
#[derive(Default)]
pub struct Tabs {
    open: Vec<Document>,
    /// Which of `open` is in front.
    active: usize,
}

impl Tabs {
    pub fn new() -> Self {
        Self::default()
    }

    /// The documents, in the order the strip draws them.
    pub fn all(&self) -> &[Document] {
        &self.open
    }

    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// Which document is in front.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// The document in front, if any.
    pub fn active(&self) -> Option<&Document> {
        self.open.get(self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Document> {
        let active = self.active;
        self.open.get_mut(active)
    }

    /// Opens `doc`, or brings the file already open in front.
    ///
    /// Opening the same file twice is a mistake a person makes constantly — pressing a tree row
    /// that is already showing — and a second copy of one file would let two edits diverge with
    /// only one of them surviving the save. The path decides, so the same file is one tab.
    pub fn open(&mut self, doc: Document) {
        if let Some(index) = self.open.iter().position(|d| d.path == doc.path) {
            self.active = index;
            return;
        }
        self.open.push(doc);
        self.active = self.open.len() - 1;
    }

    /// Brings one tab in front.
    pub fn select(&mut self, index: usize) {
        if index < self.open.len() {
            self.active = index;
        }
    }

    /// Closes one tab and answers whether it had unsaved changes.
    ///
    /// The caller decides what to do about that; this only reports, because a close that refused
    /// on its own would leave the caller unable to offer the choice.
    pub fn close(&mut self, index: usize) -> bool {
        if index >= self.open.len() {
            return false;
        }
        let was_dirty = self.open[index].dirty;
        self.open.remove(index);
        // Closing the front tab brings its neighbour forward: the one after it when there is one,
        // else the last. That keeps the strip from jumping to the first tab on every close.
        if self.active >= self.open.len() {
            self.active = self.open.len().saturating_sub(1);
        }
        was_dirty
    }

    /// Which tabs have unsaved changes, in order.
    pub fn dirty(&self) -> Vec<bool> {
        self.open.iter().map(|d| d.dirty).collect()
    }

    /// The path of the document in front, for the "already open?" question a caller asks before
    /// reading a file it may not need to read.
    pub fn active_path(&self) -> Option<&std::path::Path> {
        self.active().map(|d| d.path.as_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn doc(rel: &str) -> Document {
        Document {
            path: PathBuf::from(format!("/repo/{rel}")),
            rel: String::from(rel),
            lines: Vec::new(),
            language: None,
            model: rune_edit::TextEdit::new(String::new()),
            dirty: false,
        }
    }

    /// Three files open means three tabs, and the newest is in front.
    #[test]
    fn opening_files_adds_tabs() {
        let mut tabs = Tabs::new();
        assert!(tabs.is_empty());
        tabs.open(doc("a.txt"));
        tabs.open(doc("b.txt"));
        tabs.open(doc("c.txt"));
        assert_eq!(tabs.len(), 3);
        assert_eq!(tabs.active().expect("a document").rel, "c.txt");
    }

    /// Opening a file that is already open brings it forward rather than adding a second copy:
    /// two copies of one file would let two edits diverge and only one survive a save.
    #[test]
    fn opening_an_open_file_brings_it_forward() {
        let mut tabs = Tabs::new();
        tabs.open(doc("a.txt"));
        tabs.open(doc("b.txt"));
        assert_eq!(tabs.len(), 2);

        tabs.open(doc("a.txt"));
        assert_eq!(tabs.len(), 2, "the file is one tab");
        assert_eq!(tabs.active().expect("a document").rel, "a.txt");
        assert_eq!(tabs.active_index(), 0);
    }

    /// Switching shows the chosen document and leaves the others alone.
    #[test]
    fn selecting_a_tab_shows_it() {
        let mut tabs = Tabs::new();
        tabs.open(doc("a.txt"));
        tabs.open(doc("b.txt"));
        tabs.open(doc("c.txt"));
        tabs.select(1);
        assert_eq!(tabs.active().expect("a document").rel, "b.txt");
        assert_eq!(tabs.all().len(), 3, "selecting closes nothing");
        // A selection past the end changes nothing rather than panicking.
        tabs.select(99);
        assert_eq!(tabs.active().expect("a document").rel, "b.txt");
    }

    /// Closing a tab that has changes reports them, so the caller can ask before losing them.
    #[test]
    fn closing_reports_unsaved_changes() {
        let mut tabs = Tabs::new();
        tabs.open(doc("a.txt"));
        tabs.open(doc("b.txt"));
        assert!(!tabs.close(0), "a clean tab closes quietly");
        assert_eq!(tabs.len(), 1);

        if let Some(d) = tabs.active_mut() {
            d.dirty = true;
        }
        assert!(tabs.close(0), "a changed tab says so");
        assert!(tabs.is_empty());
    }

    /// Closing the front tab brings the next one forward, and closing the last brings the one
    /// before it: the strip must not jump to the first tab on every close.
    #[test]
    fn closing_the_front_tab_brings_a_neighbour_forward() {
        let mut tabs = Tabs::new();
        tabs.open(doc("a.txt"));
        tabs.open(doc("b.txt"));
        tabs.open(doc("c.txt"));
        // c is in front (last opened). Closing it leaves b in front.
        tabs.close(2);
        assert_eq!(tabs.active().expect("a document").rel, "b.txt");

        // Closing b (index 1, now the front) leaves a.
        tabs.close(1);
        assert_eq!(tabs.active().expect("a document").rel, "a.txt");
    }

    /// The dirty flags a strip draws its markers from.
    #[test]
    fn the_dirty_flags_follow_the_documents() {
        let mut tabs = Tabs::new();
        tabs.open(doc("a.txt"));
        tabs.open(doc("b.txt"));
        if let Some(d) = tabs.all().first() {
            assert!(!d.dirty);
        }
        if let Some(d) = tabs.active_mut() {
            d.dirty = true;
        }
        assert_eq!(tabs.dirty(), vec![false, true]);
    }
}
