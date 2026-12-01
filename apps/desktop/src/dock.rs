// @author: yangtaiwei
//! Where the panels sit: the tool window and the project tree each dock to one side.
//!
//! IDEA's Workbench lets a tool window be dragged to any edge, floated into its own OS window,
//! and stacked with another at the same edge. This shell does the part that earns its keep on a
//! window this size — choosing a side and remembering it — and says plainly what it does not do,
//! rather than growing a drag machine with no floating windows behind it.
//!
//! The choice is a window preference, not a project setting, so it lives beside the trust store
//! rather than in `settings.toml`: opening a different repository must not move the panels.

use std::path::{Path, PathBuf};

/// An edge a panel can dock to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 3] = [Side::Left, Side::Right, Side::Bottom];

    pub fn label(self) -> &'static str {
        match self {
            Side::Left => "Left",
            Side::Right => "Right",
            Side::Bottom => "Bottom",
        }
    }

    /// Whether the panel takes a column (left/right) rather than a strip along the bottom.
    pub fn is_column(self) -> bool {
        !matches!(self, Side::Bottom)
    }

    fn from_label(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.label().eq_ignore_ascii_case(text))
    }
}

/// The layout: which edge each of the two panels sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    /// The tabbed tool window (Local Changes, Log, Shelf, GitHub).
    pub tool: Side,
    /// The project tree.
    pub tree: Side,
}

impl Default for Dock {
    /// IDEA's default: the project tree on the left, the tool window along the bottom.
    fn default() -> Self {
        Self { tool: Side::Bottom, tree: Side::Left }
    }
}

impl Dock {
    /// The order they appear when both sit on the same edge: the tree is the navigation, so it
    /// comes first from the left and last from the right.
    pub fn same_edge(&self) -> bool {
        self.tool == self.tree
    }

    /// Whether the tool window is drawn as a bottom strip.
    pub fn tool_is_strip(&self) -> bool {
        !self.tool.is_column()
    }

    /// The line the layout file holds.
    pub fn encode(&self) -> String {
        format!("tool={}\ntree={}\n", self.tool.label(), self.tree.label())
    }

    /// Reads a layout file's text; anything unrecognised keeps the default for that panel, so a
    /// hand-edited file cannot leave the window with no panels.
    pub fn decode(text: &str) -> Self {
        let mut dock = Dock::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Some(side) = Side::from_label(value.trim()) else {
                continue;
            };
            match key.trim() {
                "tool" => dock.tool = side,
                "tree" => dock.tree = side,
                _ => {}
            }
        }
        dock
    }
}

/// The layout file, beside the trust store.
pub struct Store {
    file: PathBuf,
}

impl Store {
    pub fn load(config_dir: &Path) -> Self {
        Self { file: config_dir.join("layout.toml") }
    }

    /// The saved layout, or the default when the file is missing or unreadable.
    pub fn get(&self) -> Dock {
        std::fs::read_to_string(&self.file).map(|t| Dock::decode(&t)).unwrap_or_default()
    }

    pub fn set(&self, dock: Dock) -> Result<(), String> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&self.file, dock.encode()).map_err(|e| format!("{}: {e}", self.file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// IDEA's default is the tree on the left and the tool window along the bottom: that leaves
    /// the editor the whole middle, which is what the window is for.
    #[test]
    fn the_default_is_tree_left_tool_bottom() {
        let dock = Dock::default();
        assert_eq!(dock.tree, Side::Left);
        assert_eq!(dock.tool, Side::Bottom);
        assert!(!dock.same_edge());
        assert!(dock.tool_is_strip());
    }

    /// A layout survives the round trip through the file, which is the whole point of saving it.
    #[test]
    fn a_layout_round_trips() {
        let dock = Dock { tool: Side::Right, tree: Side::Left };
        assert_eq!(Dock::decode(&dock.encode()), dock);
    }

    /// A hand-edited or truncated file keeps the default for the panel it cannot read, rather
    /// than leaving that panel with no side at all.
    #[test]
    fn an_unreadable_file_keeps_the_default() {
        assert_eq!(Dock::decode(""), Dock::default());
        assert_eq!(Dock::decode("nonsense"), Dock::default());
        assert_eq!(Dock::decode("tool=Sideways\ntree=Left"), Dock::default());
    }

    /// One readable line still applies while the other keeps its default.
    #[test]
    fn one_readable_line_applies_alone() {
        let dock = Dock::decode("tool=Right\n");
        assert_eq!(dock.tool, Side::Right);
        assert_eq!(dock.tree, Dock::default().tree);
    }

    /// Bottom is the only side that is a strip; left and right are columns.
    #[test]
    fn only_the_bottom_is_a_strip() {
        assert!(Side::Left.is_column());
        assert!(Side::Right.is_column());
        assert!(!Side::Bottom.is_column());
    }

    /// Two panels on one edge is a thing the layout has to answer for.
    #[test]
    fn the_same_edge_is_known() {
        assert!(Dock { tool: Side::Right, tree: Side::Right }.same_edge());
        assert!(!Dock { tool: Side::Bottom, tree: Side::Left }.same_edge());
    }

    /// Every side has a distinct label, because the labels are what the commands read.
    #[test]
    fn every_side_is_labelled_once() {
        let mut seen = std::collections::HashSet::new();
        for side in Side::ALL {
            assert!(seen.insert(side.label()), "duplicate label {}", side.label());
            assert_eq!(Side::from_label(side.label()), Some(side));
        }
    }

    /// The store reads a file it never wrote as the default, and writes one it can read back.
    #[test]
    fn the_store_round_trips_on_disk() {
        let dir = std::env::temp_dir().join(format!("gitrune-dock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::load(&dir);
        assert_eq!(store.get(), Dock::default(), "a missing file is the default");

        let dock = Dock { tool: Side::Left, tree: Side::Right };
        store.set(dock).expect("write");
        assert_eq!(Store::load(&dir).get(), dock);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
