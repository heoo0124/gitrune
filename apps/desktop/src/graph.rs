// @author: yangtaiwei
//! Commit-graph lanes, ported from the Tauri shell's `features/vcs/graph.ts`.
//!
//! The input is commits in topological order (children before parents), which is what
//! `git log --topo-order` gives and what `ide-vcs`'s `LogOrder::Topo` asks for. The output is one
//! [`Row`] per commit: the commit's own lane, and the line segments entering from above and
//! leaving below.
//!
//! A lane is a column holding the id of the commit whose line currently occupies it. When a
//! commit is reached, the lane already leading to it is kept (so a branch keeps its column);
//! its first parent continues that lane and later parents take free lanes or join a lane that
//! already leads to them.

/// A line segment: which lane it starts in, which it ends in, and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub from: usize,
    pub to: usize,
    pub color: usize,
    /// The link skips commits that the log's filters hide.
    pub dashed: bool,
}

/// One commit's row in the graph.
#[derive(Clone, Debug)]
pub struct Row {
    /// The lane the commit's node sits in.
    pub lane: usize,
    pub color: usize,
    /// The top half: lines entering from the previous row.
    pub up: Vec<Segment>,
    /// The bottom half: lines leaving towards the next row.
    pub down: Vec<Segment>,
    /// How many lane columns this row spans.
    pub width: usize,
}

/// A commit as the graph needs it.
pub struct Node<'a> {
    pub id: &'a str,
    pub parents: &'a [String],
    /// Per parent: the link skips hidden commits.
    pub dashed: &'a [bool],
}

#[derive(Clone, Debug)]
struct Lane {
    id: String,
    color: usize,
    dashed: bool,
}

/// The lane state carried between rows, so pages can be appended.
#[derive(Default)]
pub struct State {
    lanes: Vec<Option<Lane>>,
    next_color: usize,
}

fn first_free(lanes: &[Option<Lane>]) -> usize {
    lanes.iter().position(Option::is_none).unwrap_or(lanes.len())
}

/// A colour for a stable edge: derived from the id so the same commit keeps its colour across
/// refreshes and pages.
fn stable_color(id: &str) -> usize {
    let mut hash: u32 = 2_166_136_261;
    for byte in id.bytes() {
        hash = (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
    }
    hash as usize
}

impl State {
    /// Lays out `nodes` (topological order), continuing from the lanes this state holds.
    pub fn layout(&mut self, nodes: &[Node<'_>]) -> Vec<Row> {
        let mut rows = Vec::with_capacity(nodes.len());
        for node in nodes {
            rows.push(self.row(node, nodes));
        }
        rows
    }

    fn row(&mut self, node: &Node<'_>, nodes: &[Node<'_>]) -> Row {
        let matching: Vec<usize> = self
            .lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_ref().is_some_and(|l| l.id == node.id))
            .map(|(i, _)| i)
            .collect();

        let (lane, color) = match matching.first() {
            Some(&lane) => (lane, self.lanes[lane].as_ref().expect("matched a lane").color),
            None => {
                let lane = first_free(&self.lanes);
                let color = stable_color(node.id);
                (lane, color)
            }
        };
        let width_before = self.lanes.len();

        // Lines entering: every live lane reaches this row, converging onto the slot the commit
        // took when the lane was already carrying it.
        let up: Vec<Segment> = self
            .lanes
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let lane = l.as_ref()?;
                Some(Segment {
                    from: i,
                    to: if lane.id == node.id { lane_owner(&matching, i) } else { i },
                    color: lane.color,
                    dashed: lane.dashed,
                })
            })
            .collect();

        for &m in &matching {
            self.lanes[m] = None;
        }
        if lane >= self.lanes.len() {
            self.lanes.resize(lane + 1, None);
        }
        self.lanes[lane] = None;

        let mut down: Vec<Segment> = self
            .lanes
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let lane = l.as_ref()?;
                Some(Segment { from: i, to: i, color: lane.color, dashed: lane.dashed })
            })
            .collect();

        for (k, parent) in node.parents.iter().enumerate() {
            let dashed = node.dashed.get(k).copied().unwrap_or(false);
            // A parent the log does not contain still gets a line that leaves the row, so the
            // graph reads correctly at a filter's edge.
            let known = nodes.iter().any(|n| n.id == parent.as_str());
            let _ = known;

            if k == 0 {
                // The first parent continues this commit's lane, as `git log --graph` draws it.
                self.lanes[lane] = Some(Lane { id: parent.clone(), color, dashed });
                down.push(Segment { from: lane, to: lane, color, dashed });
                continue;
            }
            if let Some(existing) = self.lanes.iter().position(|l| l.as_ref().is_some_and(|l| l.id == *parent)) {
                let other = self.lanes[existing].as_ref().expect("just matched").color;
                down.push(Segment { from: lane, to: existing, color: other, dashed });
                continue;
            }
            let slot = first_free(&self.lanes);
            let col = stable_color(parent);
            if slot >= self.lanes.len() {
                self.lanes.resize(slot + 1, None);
            }
            self.lanes[slot] = Some(Lane { id: parent.clone(), color: col, dashed });
            down.push(Segment { from: lane, to: slot, color: col, dashed });
            self.next_color = self.next_color.max(col + 1);
        }

        while self.lanes.last().is_some_and(Option::is_none) {
            self.lanes.pop();
        }
        let width_after = down.iter().map(|s| s.to + 1).max().unwrap_or(0);
        Row { lane, color, up, down, width: width_before.max(width_after).max(lane + 1) }
    }
}

/// The lane a converging segment lands in: the first lane that was already carrying this commit.
fn lane_owner(matching: &[usize], i: usize) -> usize {
    matching.first().copied().unwrap_or(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node<'a>(id: &'a str, parents: &'a [String]) -> Node<'a> {
        Node { id, parents, dashed: &[] }
    }

    /// A straight line of commits stays in one lane.
    #[test]
    fn a_linear_history_is_one_lane() {
        let parents = [String::from("b")];
        let parents2 = [String::from("c")];
        let nodes = vec![node("a", &parents), node("b", &parents2), node("c", &[])];
        let rows = State::default().layout(&nodes);
        assert_eq!(rows.iter().map(|r| r.lane).collect::<Vec<_>>(), vec![0, 0, 0]);
        assert_eq!(rows[0].width, 1);
        // The first commit has nothing above it.
        assert!(rows[0].up.is_empty());
        assert_eq!(rows[0].down.len(), 1);
        assert_eq!(rows[0].down[0], Segment { from: 0, to: 0, color: rows[0].color, dashed: false });
    }

    /// A merge opens a second lane for the side branch and closes it at the common parent.
    #[test]
    fn a_merge_opens_and_closes_a_lane() {
        let merge_parents = [String::from("m1"), String::from("side")];
        let m1_parents = [String::from("base")];
        let side_parents = [String::from("base")];
        let nodes = vec![
            node("merge", &merge_parents),
            node("m1", &m1_parents),
            node("side", &side_parents),
            node("base", &[]),
        ];
        let rows = State::default().layout(&nodes);
        assert_eq!(rows[0].lane, 0, "the merge sits in the first lane");
        assert_eq!(rows[0].down.len(), 2, "two lines leave a merge");
        assert_eq!(rows[0].width, 2, "the merge spans both lanes");
        // The side branch gets its own column.
        assert_eq!(rows[2].lane, 1, "the side commit is in the second lane");
    }

    /// Two branches rooted at the same commit converge: the tip of the second joins the first
    /// parent's lane instead of opening a third.
    #[test]
    fn parents_that_share_a_lane_are_joined() {
        let p = [String::from("shared")];
        let nodes = vec![node("x", &p), node("y", &p), node("shared", &[])];
        let rows = State::default().layout(&nodes);
        assert!(rows[1].width >= 2);
        // `shared` is in one lane and both branches reach it.
        assert_eq!(rows[2].lane, 0);
        assert_eq!(rows[2].up.len(), 2, "two lines enter the shared commit");
    }

    /// The same input always produces the same colours.
    #[test]
    fn colours_are_stable() {
        let p = [String::from("b")];
        let nodes = vec![node("a", &p), node("b", &[])];
        let first = State::default().layout(&nodes);
        let second = State::default().layout(&nodes);
        assert_eq!(first[0].color, second[0].color);
    }

    /// A commit with no parents ends its lane: nothing leaves the row below it.
    #[test]
    fn the_root_ends_its_lane() {
        let p = [String::from("root")];
        let nodes = vec![node("child", &p), node("root", &[])];
        let rows = State::default().layout(&nodes);
        assert_eq!(rows[1].down.len(), 0, "the root has no lines leaving it");
        assert_eq!(rows[1].up.len(), 1, "the child's line still enters it");
    }

    /// The octopus case: three parents open two extra lanes, and every one of them is drawn.
    #[test]
    fn an_octopus_merge_opens_a_lane_per_extra_parent() {
        let parents = [String::from("a"), String::from("b"), String::from("c")];
        let nodes = vec![node("m", &parents), node("a", &[]), node("b", &[]), node("c", &[])];
        let rows = State::default().layout(&nodes);
        assert_eq!(rows[0].down.len(), 1 + 2, "first parent keeps the lane, two open");
        assert_eq!(rows[0].width, 3, "three lanes are spanned");
        // Each parent lands in its own lane.
        let parents_lanes: Vec<usize> = rows[1..].iter().map(|r| r.lane).collect();
        let mut sorted = parents_lanes.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2], "each parent occupies a distinct lane");
    }

    /// Lanes stay put while they live: a side branch does not shuffle the main line's column.
    #[test]
    fn a_long_side_branch_keeps_the_main_lane_in_place() {
        // main: a1 -> a2 -> base; side: b1 -> b2 -> base, merged at m.
        let m_parents = [String::from("a1"), String::from("b1")];
        let a1p = [String::from("a2")];
        let a2p = [String::from("base")];
        let b1p = [String::from("b2")];
        let b2p = [String::from("base")];
        let nodes = vec![
            node("m", &m_parents),
            node("a1", &a1p),
            node("b1", &b1p),
            node("a2", &a2p),
            node("b2", &b2p),
            node("base", &[]),
        ];
        let rows = State::default().layout(&nodes);
        assert_eq!(rows[0].lane, 0);
        assert_eq!(rows[1].lane, 0, "the first parent's line stays in lane 0");
        assert_eq!(rows[2].lane, 1, "the side branch keeps lane 1");
        assert_eq!(rows[3].lane, 0);
        assert_eq!(rows[4].lane, 1);
    }

    /// Layout is incremental: laying out the first half and then the rest from the returned
    /// state gives the same rows as laying out everything at once. The log pages that way.
    #[test]
    fn laying_out_in_pages_matches_one_pass() {
        let p = [String::from("b")];
        let nodes = vec![node("a", &p), node("b", &[])];
        let whole = State::default().layout(&nodes);

        let mut pages = State::default();
        let first = pages.layout(&nodes[..1]);
        let second = pages.layout(&nodes[1..]);
        let joined: Vec<Row> = first.into_iter().chain(second).collect();

        assert_eq!(joined.len(), whole.len());
        for (a, b) in joined.iter().zip(&whole) {
            assert_eq!((a.lane, a.color, a.width), (b.lane, b.color, b.width));
        }
    }

    /// An empty page lays nothing out and does not disturb the state.
    #[test]
    fn an_empty_page_is_harmless() {
        let mut state = State::default();
        assert!(state.layout(&[]).is_empty());
        let p = [String::from("b")];
        let rows = state.layout(&[node("a", &p)]);
        assert_eq!(rows.len(), 1);
    }
}
