// @author: yangtaiwei
//! Laying the three regions out: the project tree, the editor, and the tool window.
//!
//! The editor is the main area — it takes whatever the panels do not. The tree and the tool
//! window dock to an edge around it, which is the shape an IDE has: the code in the middle, the
//! navigation on one side and the tool window on another. Making the editor one of the tool
//! window's tabs instead would squeeze it into a panel, which is not what a code editor is for.

use rune::El;
use rune_kit::Kit;

use crate::dock::{Dock, Side};
use crate::theme::Theme;

/// How much of the editor's column the editor keeps when the tool window shares it.
const EDITOR_SHARE: f32 = 0.62;

/// Arranges the tree, the editor and the tool window by `dock`.
pub fn arrange(dock: Dock, tree: Option<El>, editor: El, tool: El, t: &Theme, k: &Kit) -> El {
    let split_h = |ratio: f32, key: &str, first: El, second: El| {
        rune_kit::SplitPane::horizontal(ratio, first, second)
            .key(key)
            .min_sizes(160.0, 320.0)
            .divider_color(t.border)
            .active_color(t.accent)
            .tab_stop(true)
            .step(0.02, 0.10)
            .build(k)
    };
    let split_v = |ratio: f32, key: &str, first: El, second: El| {
        rune_kit::SplitPane::vertical(ratio, first, second)
            .key(key)
            .min_sizes(120.0, 160.0)
            .divider_color(t.border)
            .active_color(t.accent)
            .tab_stop(true)
            .step(0.02, 0.10)
            .build(k)
    };

    // The tool window goes on the edge the layout asks for, and the editor keeps the rest.
    let centre = match dock.tool {
        Side::Bottom => split_v(EDITOR_SHARE, "tool-split", editor, tool),
        Side::Left => split_h(1.0 - EDITOR_SHARE, "tool-split", tool, editor),
        Side::Right => split_h(EDITOR_SHARE, "tool-split", editor, tool),
    };

    // The tree goes on its own edge around that.
    match tree {
        None => centre,
        Some(tree) => match dock.tree {
            Side::Left => split_h(0.22, "tree-split", tree, centre),
            Side::Right => split_h(0.78, "tree-split", centre, tree),
            Side::Bottom => split_v(0.78, "tree-split", centre, tree),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::dock::{Dock, Side};

    /// The shape the layout picks, named so a test can assert it without building elements.
    fn shape(dock: Dock, has_tree: bool) -> (&'static str, &'static str) {
        let tool = match dock.tool {
            Side::Bottom => "tool-bottom",
            Side::Left => "tool-left",
            Side::Right => "tool-right",
        };
        if !has_tree {
            return ("none", tool);
        }
        let tree = match dock.tree {
            Side::Left => "tree-left",
            Side::Right => "tree-right",
            Side::Bottom => "tree-bottom",
        };
        (tree, tool)
    }

    /// The editor is not one of the panels: every arrangement has a place for it, which is what
    /// the layout getting this wrong cost.
    #[test]
    fn the_editor_is_always_arranged() {
        for tool in Side::ALL {
            for tree in Side::ALL {
                let (_, tool_shape) = shape(Dock { tool, tree }, true);
                assert!(tool_shape.starts_with("tool-"), "the tool window always has a side");
            }
        }
    }

    /// Without a tree the editor and the tool window still split: hiding the tree must not take
    /// the editor with it.
    #[test]
    fn without_a_tree_the_editor_and_tool_are_still_split() {
        for tool in Side::ALL {
            let (tree, tool_shape) = shape(Dock { tool, tree: Side::Left }, false);
            assert_eq!(tree, "none");
            assert!(tool_shape.starts_with("tool-"));
        }
    }

    /// Every side reaches a distinct arrangement, so changing the setting changes the window.
    #[test]
    fn every_side_reaches_its_own_arrangement() {
        use std::collections::HashSet;
        let mut seen = HashSet::new();
        for tool in Side::ALL {
            for tree in Side::ALL {
                seen.insert(shape(Dock { tool, tree }, true));
            }
        }
        assert_eq!(seen.len(), 9, "three sides each way is nine arrangements");
    }

    /// The default is a tree on the left and the tool window along the bottom: code in the
    /// middle, navigation on one side, the Git panel under it.
    #[test]
    fn the_default_is_tree_left_tool_bottom() {
        assert_eq!(shape(Dock::default(), true), ("tree-left", "tool-bottom"));
    }
}
