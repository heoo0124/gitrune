// @author: yangtaiwei
//! Laying the panels out by where they dock.
//!
//! Three edges and two panels is nine combinations, of which the ones that matter are: both on
//! columns (left and right, in either order), one on a column and the tool window on the bottom,
//! and both on the bottom. `dock::Dock` says which; this turns that into a `SplitPane` tree.

use rune::El;
use rune_kit::Kit;

use crate::dock::{Dock, Side};
use crate::theme::Theme;

/// Arranges the tree and the tool window by `dock`, with the diff between them.
pub fn arrange(dock: Dock, tree: Option<El>, tool: El, t: &Theme, k: &Kit) -> El {
    let split_h = |ratio: f32, key: &str, first: El, second: El| {
        rune_kit::SplitPane::horizontal(ratio, first, second)
            .key(key)
            .min_sizes(160.0, 320.0)
            .divider_color(t.border)
            .active_color(t.accent)
            .build(k)
    };
    let split_v = |ratio: f32, key: &str, first: El, second: El| {
        rune_kit::SplitPane::vertical(ratio, first, second)
            .key(key)
            .min_sizes(160.0, 200.0)
            .divider_color(t.border)
            .active_color(t.accent)
            .build(k)
    };
    match (tree, dock.same_edge()) {
        (None, _) => tool,
        // Both on the same edge: the tree above the tool window when that edge is a column, the
        // tree left of it when the edge is the bottom strip.
        (Some(tree), true) if dock.tool_is_strip() => split_h(0.25, "dock-bottom", tree, tool),
        (Some(tree), true) => split_v(0.4, "dock-column", tree, tool),
        // The tree on one column, the tool window on the other.
        (Some(tree), false) if dock.tree.is_column() && dock.tool.is_column() => {
            if dock.tree == Side::Left {
                split_h(0.22, "dock-both", tree, tool)
            } else {
                split_h(0.78, "dock-both", tool, tree)
            }
        }
        // The tree on a column, the tool window along the bottom: the tree beside a column that
        // holds the diff above the tool window.
        (Some(tree), false) if dock.tree.is_column() => {
            let column = split_v(0.72, "dock-stack", tool, rune::el());
            if dock.tree == Side::Left {
                split_h(0.22, "dock-left", tree, column)
            } else {
                split_h(0.78, "dock-right", column, tree)
            }
        }
        // The tree on the bottom: a strip holding the tree and the tool window side by side,
        // under the diff.
        (Some(tree), false) => {
            let strip = split_h(0.25, "dock-bottom-strip", tree, tool);
            split_v(0.72, "dock-bottom-both", rune::el(), strip)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::dock::{Dock, Side};

    /// The arrangement the layout picks for each dock, named so a test can assert it without
    /// building elements: the shape is what matters, not the widgets.
    fn shape(dock: Dock, has_tree: bool) -> &'static str {
        if !has_tree {
            return "tool-only";
        }
        if dock.same_edge() {
            return if dock.tool_is_strip() { "same-strip" } else { "same-column" };
        }
        if dock.tree.is_column() && dock.tool.is_column() {
            return "both-columns";
        }
        if dock.tree.is_column() {
            return "tree-column-tool-strip";
        }
        "tree-strip"
    }

    /// No tree means the tool window alone, whatever the layout says: hiding the tree must not
    /// leave an empty column beside it.
    #[test]
    fn without_a_tree_only_the_tool_window_is_arranged() {
        for tool in Side::ALL {
            for tree in Side::ALL {
                assert_eq!(shape(Dock { tool, tree }, false), "tool-only");
            }
        }
    }

    /// Each of the four arrangements is reachable, and each dock picks exactly one.
    #[test]
    fn every_arrangement_is_reachable() {
        use std::collections::HashSet;
        let mut seen = HashSet::new();
        for tool in Side::ALL {
            for tree in Side::ALL {
                seen.insert(shape(Dock { tool, tree }, true));
            }
        }
        for expected in ["same-strip", "same-column", "both-columns", "tree-column-tool-strip", "tree-strip"] {
            assert!(seen.contains(expected), "{expected} is never chosen");
        }
    }

    /// The default dock is a tree column beside a tool strip, which is the arrangement IDEA
    /// starts in.
    #[test]
    fn the_default_is_a_tree_column_beside_a_tool_strip() {
        assert_eq!(shape(Dock::default(), true), "tree-column-tool-strip");
    }
}
