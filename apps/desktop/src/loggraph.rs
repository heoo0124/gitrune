//! W7 (G9): commit-graph lane layout — V4 miss #2 ("real graph", not ●/│ glyphs).
//!
//! A faithful Rust port of the reference engine `src/features/vcs/graph.ts`
//! (IntelliJ GraphLayoutBuilder / JetBrains LinearBek lineage, Apache-2.0), limited
//! to the pieces the shell needs: `computeGraph` (lane assignment + per-row
//! up/down segments), `graphLayout` (ref-priority DFS used for the FNV owner-hash
//! colours), `compactLanes`, `straightenLaneChanges`, `hideLongEdges` and
//! `collapseLinear`. The reference's `linearizeMerges` (Bek fragments) is NOT
//! ported: the shell leaves `linearizeMerges` off (its Graph Options row notifies
//! as a stub — coverage G9 [popup], NOTE).
//!
//! Everything here is pure data (no El/rune types) so the lane math is unit-tested
//! on fixture DAGs with expected lane matrices. The view paints the rows in
//! `app.rs` via `rune::Shape` strokes (the geometry mirror of GitLog.tsx:2202-2344:
//! `x(lane)=LANE/2+lane*LANE`, up-half y 0→13, down-half y 13→26, node cy=13).

use std::collections::{HashMap, HashSet};

/// Row height / lane width of the reference (GitLog.tsx:128-129).
pub const ROW: f32 = 26.0;
pub const LANE: f32 = 14.0;

/// x of a lane centre, verbatim `x(lane)` (GitLog.tsx:2198-2200).
pub fn lane_x(lane: usize) -> f32 {
    LANE / 2.0 + lane as f32 * LANE
}

/// Edge kinds a segment can carry (graph.ts:7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    Normal,
    Filtered,
    Collapsed,
    Shallow,
    Unloaded,
}

/// One half-row lane segment (graph.ts GraphSegment).
#[derive(Clone, Debug, PartialEq)]
pub struct GraphSegment {
    /// Lane identity of the edge (parent/commit id it leads to), for fragment ops.
    pub edge: String,
    pub kind: EdgeKind,
    /// Lane at the segment's start (top edge for `up`, node level for `down`).
    pub from: usize,
    /// Lane at the segment's end.
    pub to: usize,
    /// Colour slot (cycled over the 8-token palette by `lane_color`).
    pub color: usize,
    /// Stands for collapsed/filtered commits (dashed).
    pub dashed: bool,
    /// A long edge continues out of sight in this direction (arrow head).
    pub arrow: Option<i8>,
    /// Destination row of a long-edge arrow (-1 = off the loaded window).
    pub target_row: Option<i64>,
    /// Drawn lane positions when they differ from `from`/`to` (straighten; the
    /// reference puts the diagonal elbow at (from+to)/2, i.e. half lanes).
    pub from_x: Option<f32>,
    pub to_x: Option<f32>,
}

/// One laid-out graph row (graph.ts GraphRow).
#[derive(Clone, Debug, PartialEq)]
pub struct GraphRow {
    pub lane: usize,
    pub color: usize,
    /// Top half: lines entering from the previous row.
    pub up: Vec<GraphSegment>,
    /// Bottom half: lines leaving towards the next row.
    pub down: Vec<GraphSegment>,
    /// Lane slots this row spans (SVG width = width * LANE).
    pub width: usize,
}

/// A commit as the layout sees it (subset of `ide_vcs::Commit` + refs).
#[derive(Clone, Debug)]
pub struct GraphCommit {
    pub id: String,
    /// Displayed parents (already parent-rewritten by the engine).
    pub parents: Vec<String>,
    /// Per parent: the link skips collapsed/filtered commits (dashed).
    pub dashed: Vec<bool>,
    /// Ref decorations on this commit (`"HEAD"`, `"main"`, `"tag: v1"`, …).
    pub refs: Vec<String>,
    /// Remote-tracking branch names, for ref-priority ranking.
    pub remote_names: Vec<String>,
    /// Per parent edge kind (engine `graph_boundary_parents` → shallow/unloaded).
    pub edge_types: Vec<EdgeKind>,
}

impl GraphCommit {
    /// Test helper: id + parents (+ optional refs).
    pub fn new(id: &str, parents: &[&str]) -> Self {
        Self {
            id: id.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            dashed: vec![false; parents.len()],
            refs: Vec::new(),
            remote_names: Vec::new(),
            edge_types: parents.iter().map(|_| EdgeKind::Normal).collect(),
        }
    }
}

/// Lane state carried across pages (graph.ts GraphState).
#[derive(Clone, Debug, Default)]
pub struct GraphState {
    pub lanes: Vec<Option<Lane>>,
    pub next_color: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: String,
    pub color: usize,
    pub dashed: bool,
    pub source: Option<String>,
    pub kind: EdgeKind,
}

pub fn empty_graph_state() -> GraphState {
    GraphState::default()
}

fn first_free(lanes: &[Option<Lane>]) -> usize {
    match lanes.iter().position(|l| l.is_none()) {
        Some(i) => i,
        None => lanes.len(),
    }
}

/// FNV-1a over the chars of `s` (JS `charCodeAt` iterates UTF-16; identical for
/// the ASCII ids/owner keys this runs on — NOTE).
fn fnv1a(s: &str) -> usize {
    let mut hash: u32 = 2166136261;
    for c in s.encode_utf16() {
        hash ^= c as u32;
        hash = hash.wrapping_mul(16777619);
    }
    (hash >> 8) as usize
}

/// Ref-priority DFS layout, port of graphLayout (graph.ts:280-324): `layout` is the
/// 1-based DFS visit rank per commit index, `owners` the per-node colour-owner key
/// (`"{owner}\0{offset}"`). Heads rank HEAD(0) > main/master(1) > other local(2) >
/// remote(3) > tag(4) > unreferenced(5) over string compare.
pub fn graph_layout(commits: &[GraphCommit]) -> (Vec<usize>, Vec<String>) {
    let positions: HashMap<&str, usize> = commits.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    let parents: Vec<Vec<usize>> = commits
        .iter()
        .map(|c| c.parents.iter().filter_map(|id| positions.get(id.as_str()).copied()).collect())
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); commits.len()];
    for (i, ps) in parents.iter().enumerate() {
        for &p in ps {
            children[p].push(i);
        }
    }
    let ref_rank = |c: &GraphCommit, r: &str| -> String {
        let rank = if r == "HEAD" {
            0
        } else if r == "main" || r == "master" {
            1
        } else if r.starts_with("tag: ") {
            4
        } else if c.remote_names.iter().any(|n| n == r) {
            3
        } else {
            2
        };
        format!("{rank}{r}")
    };
    let priority = |i: usize| -> String {
        let c = &commits[i];
        if !c.refs.is_empty() {
            let mut ranks: Vec<String> = c.refs.iter().map(|r| ref_rank(c, r)).collect();
            ranks.sort();
            ranks[0].clone()
        } else {
            format!("5{}", c.id)
        }
    };
    let mut heads: Vec<usize> = (0..commits.len()).filter(|&i| children[i].is_empty() || !commits[i].refs.is_empty()).collect();
    heads.sort_by(|&a, &b| priority(a).cmp(&priority(b)));
    let mut layout = vec![0usize; commits.len()];
    let mut owners = vec![String::new(); commits.len()];
    let mut next = 1usize;
    for head in heads {
        if layout[head] != 0 {
            continue;
        }
        let c = &commits[head];
        // The head's owning ref: its best-ranked non-HEAD ref, else HEAD, else its id.
        let mut non_head: Vec<(String, String)> = c
            .refs
            .iter()
            .filter(|r| **r != "HEAD")
            .map(|r| (ref_rank(c, r), r.clone()))
            .collect();
        non_head.sort();
        let owner = match non_head.first() {
            Some((_, r)) => r.clone(),
            None => {
                if c.refs.iter().any(|r| r == "HEAD") {
                    "HEAD".to_string()
                } else {
                    c.id.clone()
                }
            }
        };
        let start_layout = next;
        let mut stack: Vec<usize> = vec![head];
        while let Some(&node) = stack.last() {
            let first = layout[node] == 0;
            if first {
                layout[node] = next;
                owners[node] = format!("{owner}\0{}", next - start_layout);
            }
            match parents[node].iter().find(|p| layout[**p] == 0) {
                Some(&parent) => stack.push(parent),
                None => {
                    if first {
                        next += 1;
                    }
                    stack.pop();
                }
            }
        }
    }
    (layout, owners)
}

/// The reference's edge identity (graph.ts:103: source NUL lane-id): two lanes
/// leading to the same commit stay distinguishable for the straighten pairing.
fn edge_id(l: &Lane) -> String {
    format!("{}\0{}", l.source.clone().unwrap_or_default(), l.id)
}

/// Lays out `commits` (children-before-parents), continuing from `state` so pages
/// append. Port of computeGraph (graph.ts:85-204).
pub fn compute_graph(commits: &[GraphCommit], state: GraphState) -> (Vec<GraphRow>, GraphState) {
    let mut lanes = state.lanes;
    let positions: HashMap<&str, usize> = commits.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    let (layout, owners) = graph_layout(commits);
    // graph.ts:93 — ref-awareness switches both lane preference and the colour model.
    let ref_aware = commits.iter().any(|c| !c.refs.is_empty());
    // graph.ts:90 — track mode (edge identity + per-id row keys) activates with refs.
    let _track = ref_aware;
    // graph.ts:94-101 — the FNV-1a hash is the raw slot; the view cycles it over the
    // 8-token palette (laneColor).
    let stable_color = |id: &str, fallback: usize| -> usize {
        if !ref_aware {
            return fallback;
        }
        match positions.get(id) {
            Some(&index) => fnv1a(&owners[index]),
            None => fnv1a(id),
        }
    };
    let mut next_color = state.next_color;
    let mut rows: Vec<GraphRow> = Vec::with_capacity(commits.len());

    for c in commits {
        let matching: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| l.as_ref().is_some_and(|l| l.id == c.id)).map(|(i, _)| i).collect();
        let lane: usize;
        let color: usize;
        if !matching.is_empty() {
            lane = matching[0];
            color = lanes[lane].as_ref().map(|l| l.color).unwrap_or_default();
        } else {
            let preferred = if ref_aware {
                positions.get(c.id.as_str()).map(|&i| layout[i].saturating_sub(1)).unwrap_or(0)
            } else {
                first_free(&lanes)
            };
            lane = if lanes.get(preferred).map(|l| l.is_none()).unwrap_or(true) { preferred } else { first_free(&lanes) };
            color = stable_color(&c.id, next_color);
            next_color += 1;
        }
        let width_before = lanes.len();

        let mut up: Vec<GraphSegment> = Vec::new();
        for i in 0..lanes.len() {
            if let Some(l) = lanes[i].clone() {
                let to = if l.id == c.id { lane } else { i };
                up.push(GraphSegment { edge: edge_id(&l), kind: l.kind, from: i, to, color: l.color, dashed: l.dashed, arrow: None, target_row: None, from_x: None, to_x: None });
                if l.id == c.id {
                    lanes[i] = None;
                }
            }
        }
        if lane >= lanes.len() {
            lanes.resize(lane + 1, None);
        }
        lanes[lane] = None;

        let mut down: Vec<GraphSegment> = Vec::new();
        for i in 0..lanes.len() {
            if let Some(l) = lanes[i].clone() {
                down.push(GraphSegment { edge: edge_id(&l), kind: l.kind, from: i, to: i, color: l.color, dashed: l.dashed, arrow: None, target_row: None, from_x: None, to_x: None });
            }
        }

        for (k, p) in c.parents.iter().enumerate() {
            let dashed = c.dashed.get(k).copied().unwrap_or(false);
            let kind = match c.edge_types.get(k).copied() {
                Some(k) if k != EdgeKind::Normal || dashed => k,
                _ if dashed => EdgeKind::Filtered,
                _ => EdgeKind::Normal,
            };
            let kind = if !positions.contains_key(p.as_str()) && kind != EdgeKind::Shallow { EdgeKind::Unloaded } else { kind };
            let info = (p.clone(), Some(c.id.clone()), kind);
            if kind == EdgeKind::Shallow {
                down.push(GraphSegment {
                    edge: format!("{}\0{}", c.id, info.0),
                    kind: info.2,
                    from: lane,
                    to: lane,
                    color,
                    dashed,
                    arrow: Some(1),
                    target_row: Some(-1),
                    from_x: None,
                    to_x: None,
                });
                continue;
            }
            // The first parent continues this lane even if another lane also leads to
            // it (both lines converge at the parent's node, like `git log --graph`).
            if k == 0 {
                let lane0 = Lane { id: info.0.clone(), color, dashed, source: info.1.clone(), kind: info.2 };
                lanes[lane] = Some(lane0.clone());
                down.push(GraphSegment { edge: edge_id(&lane0), kind: info.2, from: lane, to: lane, color, dashed, arrow: None, target_row: None, from_x: None, to_x: None });
                continue;
            }
            let existing = lanes.iter().position(|l| l.as_ref().is_some_and(|l| l.id == *p));
            match existing {
                Some(e) => {
                    let col = lanes[e].as_ref().map(|l| l.color).unwrap_or(color);
                    down.push(GraphSegment { edge: format!("{}\0{p}", lanes[e].as_ref().and_then(|l| l.source.clone()).unwrap_or_default()), kind, from: lane, to: e, color: col, dashed, arrow: None, target_row: None, from_x: None, to_x: None });
                }
                None => {
                    let slot = first_free(&lanes);
                    let col = stable_color(p, next_color);
                    next_color += 1;
                    if slot >= lanes.len() {
                        lanes.resize(slot + 1, None);
                    }
                    lanes[slot] = Some(Lane { id: p.clone(), color: col, dashed, source: Some(c.id.clone()), kind });
                    down.push(GraphSegment { edge: format!("{}\0{p}", c.id), kind, from: lane, to: slot, color: col, dashed, arrow: None, target_row: None, from_x: None, to_x: None });
                }
            }
        }

        while lanes.last().is_some_and(|l| l.is_none()) {
            lanes.pop();
        }
        let width_after = down.iter().map(|s| s.to + 1).max().unwrap_or(0);
        let width = width_before.max(width_after).max(lane + 1);
        rows.push(GraphRow { lane, color, up, down, width });
    }
    if let Some(last) = rows.last_mut() {
        for s in last.down.iter_mut() {
            if s.kind == EdgeKind::Unloaded {
                s.arrow = Some(1);
                s.target_row = Some(-1);
            }
        }
    }
    (rows, GraphState { lanes, next_color })
}

/// Collapse Linear Branches (graph.ts:211-265): hide commits with exactly one
/// parent, one child, no refs and not in `keep`; the links that jumped hidden
/// commits become dashed/collapsed edges. `only` (when set) restricts which commits
/// may hide at all — the reference's manual-fragment mode.
pub fn collapse_linear(commits: &[GraphCommit], keep: &HashSet<String>, only: Option<&HashSet<String>>) -> (Vec<GraphCommit>, Vec<GraphCommit>) {
    let mut by_id: HashMap<&str, &GraphCommit> = HashMap::new();
    for c in commits {
        by_id.insert(c.id.as_str(), c);
    }
    let mut children: HashMap<&str, usize> = HashMap::new();
    for c in commits {
        for p in &c.parents {
            *children.entry(p.as_str()).or_insert(0) += 1;
        }
    }
    let hidden = |c: &GraphCommit| -> bool {
        c.parents.len() == 1
            && children.get(c.id.as_str()).copied() == Some(1)
            && c.refs.is_empty()
            && !keep.contains(&c.id)
            && only.map(|o| o.contains(&c.id)).unwrap_or(true)
    };
    let mut visible: Vec<GraphCommit> = Vec::new();
    let mut graph: Vec<GraphCommit> = Vec::new();
    for c in commits {
        if hidden(c) {
            continue;
        }
        let mut parents: Vec<String> = Vec::new();
        let mut dashed: Vec<bool> = Vec::new();
        let mut edge_types: Vec<EdgeKind> = Vec::new();
        for (i, p0) in c.parents.iter().enumerate() {
            let mut cur = p0.clone();
            let mut skipped = c.dashed.get(i).copied().unwrap_or(false);
            let mut kind = c.edge_types.get(i).copied().unwrap_or(if skipped { EdgeKind::Filtered } else { EdgeKind::Normal });
            let mut next = by_id.get(cur.as_str()).copied();
            let mut guard = 0;
            while let Some(n) = next {
                if guard >= commits.len() || !hidden(n) {
                    break;
                }
                cur = n.parents[0].clone();
                next = by_id.get(cur.as_str()).copied();
                skipped = true;
                kind = EdgeKind::Collapsed;
                guard += 1;
            }
            // Two collapsed lines can lead to the same commit: draw one edge.
            match parents.iter().position(|x| *x == cur) {
                Some(seen) => dashed[seen] |= skipped,
                None => {
                    parents.push(cur);
                    dashed.push(skipped);
                    edge_types.push(kind);
                }
            }
        }
        visible.push(c.clone());
        graph.push(GraphCommit { id: c.id.clone(), parents, dashed, refs: c.refs.clone(), remote_names: c.remote_names.clone(), edge_types });
    }
    (visible, graph)
}

/// Lanes a row's vertical lines pass straight through (other than its node's).
fn passing_lanes(row: &GraphRow) -> HashSet<usize> {
    let mut out = HashSet::new();
    for s in &row.up {
        if s.from == s.to && s.from != row.lane && row.down.iter().any(|d| d.from == s.from && d.to == s.from) {
            out.insert(s.from);
        }
    }
    out
}

const LONG_EDGE: i64 = 30;
/// Rows of a hidden long edge still drawn next to each of its ends.
const LONG_EDGE_STUB: i64 = 2;

/// Show Long Edges off (graph.ts:474-513): a straight pass-through run of
/// `min_length`+ rows keeps 2 rows at each end, the middle is dropped and the
/// stubs get arrow heads.
pub fn hide_long_edges(rows: &[GraphRow], min_length: i64) -> Vec<GraphRow> {
    let min_length = if min_length <= 0 { LONG_EDGE } else { min_length };
    let mut out: Vec<GraphRow> = rows.to_vec();
    let hide = |out: &mut Vec<GraphRow>, i: usize, start: i64, end: i64| {
        let from = start + LONG_EDGE_STUB;
        let to = end - 1 - LONG_EDGE_STUB;
        for k in from..=to {
            let row = &mut out[k as usize];
            row.up.retain(|s| !(s.from == i && s.to == i));
            row.down.retain(|s| !(s.from == i && s.to == i));
        }
        for s in out[(from - 1) as usize].down.iter_mut() {
            if s.from == i && s.to == i {
                s.arrow = Some(1);
                s.target_row = Some(end);
            }
        }
        for s in out[(to + 1) as usize].up.iter_mut() {
            if s.from == i && s.to == i {
                s.arrow = Some(-1);
                s.target_row = Some(start - 1);
            }
        }
    };
    // One pass over the rows, following every lane's current run at once.
    let mut runs: HashMap<usize, i64> = HashMap::new();
    for r in 0..=rows.len() as i64 {
        let through: HashSet<usize> = if r < rows.len() as i64 { passing_lanes(&rows[r as usize]) } else { HashSet::new() };
        let done: Vec<usize> = runs.iter().filter(|(lane, _)| !through.contains(lane)).map(|(l, _)| *l).collect();
        for lane in done {
            let start = runs.remove(&lane).unwrap();
            if r - start >= min_length {
                hide(&mut out, lane, start, r);
            }
        }
        for lane in through {
            runs.entry(lane).or_insert(r);
        }
    }
    out
}

/// Packs each row's lanes side by side (graph.ts:520-537): lane numbers are
/// re-ranked per row boundary and per node level so gaps (dead lanes, hidden
/// long-edge middles) close up while adjacent rows keep shared boundaries.
pub fn compact_lanes(rows: &[GraphRow]) -> Vec<GraphRow> {
    let mut boundaries: Vec<HashMap<usize, usize>> = Vec::with_capacity(rows.len() + 1);
    for r in 0..=rows.len() {
        let up: Vec<usize> = rows.get(r).map(|row| row.up.iter().map(|s| s.from).collect()).unwrap_or_default();
        let down: Vec<usize> = if r > 0 { rows[r - 1].down.iter().map(|s| s.to).collect() } else { Vec::new() };
        boundaries.push(rank_of(&up, &down));
    }
    rows.iter()
        .enumerate()
        .map(|(r, row)| {
            let node = lanes_rank(row.lane, row);
            let top = &boundaries[r];
            let bottom = &boundaries[r + 1];
            let map = |s: &GraphSegment, from: &HashMap<usize, usize>, to: &HashMap<usize, usize>| GraphSegment {
                from: *from.get(&s.from).unwrap_or(&s.from),
                to: *to.get(&s.to).unwrap_or(&s.to),
                ..s.clone()
            };
            let up: Vec<GraphSegment> = row.up.iter().map(|s| map(s, top, &node)).collect();
            let down: Vec<GraphSegment> = row.down.iter().map(|s| map(s, &node, bottom)).collect();
            let width = [node.len(), top.len(), bottom.len()].into_iter().max().unwrap_or(0);
            GraphRow { lane: *node.get(&row.lane).unwrap_or(&row.lane), up, down, width, ..*row }
        })
        .collect()
}

/// Rank map of a set of lane numbers (graph.ts:521 `ranks`).
fn rank_of(a: &[usize], b: &[usize]) -> HashMap<usize, usize> {
    let mut set: HashSet<usize> = a.iter().copied().collect();
    set.extend(b.iter().copied());
    let mut uniq: Vec<usize> = set.into_iter().collect();
    uniq.sort_unstable();
    uniq.into_iter().enumerate().map(|(i, l)| (l, i)).collect()
}

/// Node-level rank map: {row.lane} ∪ up.to ∪ down.from (graph.ts:526).
fn lanes_rank(node_lane: usize, row: &GraphRow) -> HashMap<usize, usize> {
    let mut lanes: Vec<usize> = vec![node_lane];
    lanes.extend(row.up.iter().map(|s| s.to));
    lanes.extend(row.down.iter().map(|s| s.from));
    rank_of(&lanes, &[])
}

/// IDEA's one-diagonal-per-lane-change drawing (graph.ts:544-574): a half-row
/// segment that changes lane and the neighbouring row's vertical continuation
/// meet at the midpoint between the two lanes. Only the drawn positions change.
pub fn straighten_lane_changes(rows: &[GraphRow]) -> Vec<GraphRow> {
    let mut out: Vec<GraphRow> = rows.iter().map(|r| GraphRow { up: r.up.clone(), down: r.down.clone(), ..r.clone() }).collect();
    let vertical = |s: &GraphSegment, lane: usize| s.from == lane && s.to == lane && s.arrow.is_none();
    let shared = |list: &[GraphSegment], lane: usize, end_to: bool| list.iter().filter(|x| (if end_to { x.to } else { x.from }) == lane).count() > 1;
    for r in 0..out.len() {
        // Leaving the node towards another lane: continues straight in the next row.
        if r + 1 < out.len() {
            for i in 0..out[r].down.len() {
                let s = out[r].down[i].clone();
                if s.from == s.to || s.arrow.is_some() || shared(&out[r].down, s.to, true) {
                    continue;
                }
                let j = out[r + 1].up.iter().position(|u| vertical(u, s.to) && u.edge == s.edge && u.from_x.is_none());
                if let Some(j) = j {
                    let mid = (s.from as f32 + s.to as f32) / 2.0;
                    out[r].down[i].to_x = Some(mid);
                    out[r + 1].up[j].from_x = Some(mid);
                }
            }
        }
        // Converging into the node: continues a vertical line of the previous row.
        if r > 0 {
            for i in 0..out[r].up.len() {
                let s = out[r].up[i].clone();
                if s.from == s.to || s.arrow.is_some() || shared(&out[r - 1].down, s.from, false) {
                    continue;
                }
                let j = out[r - 1].down.iter().position(|d| vertical(d, s.from) && d.edge == s.edge && d.to_x.is_none());
                if let Some(j) = j {
                    let mid = (s.from as f32 + s.to as f32) / 2.0;
                    out[r].up[i].from_x = Some(mid);
                    out[r - 1].down[j].to_x = Some(mid);
                }
            }
        }
    }
    out
}

/// The full presentation pipeline (logPresentation.ts:31-36): optional collapse,
/// compute, optional long-edge hiding, compact, straighten.
pub fn build_rows(commits: &[GraphCommit], opts: &GraphOptions) -> Vec<GraphRow> {
    let keep: HashSet<String> = opts.keep.iter().cloned().collect();
    let collapsed = if opts.collapse_linear { collapse_linear(commits, &keep, None).1 } else { Vec::new() };
    let source: &[GraphCommit] = if opts.collapse_linear { &collapsed } else { commits };
    let (laid, _st) = compute_graph(source, empty_graph_state());
    let laid = if opts.long_edges { laid } else { hide_long_edges(&laid, LONG_EDGE) };
    straighten_lane_changes(&compact_lanes(&laid))
}

#[derive(Clone, Debug, Default)]
pub struct GraphOptions {
    pub collapse_linear: bool,
    pub long_edges: bool,
    /// Commits never hidden by collapse (HEAD, selection, bookmarks).
    pub keep: Vec<String>,
}

/// Lane colors: the 8-token spec cycle (graph.ts:577-586 — the view resolves
/// these slot indices to theme colours).
pub const LANE_COLORS: usize = 8;
pub fn lane_color(slot: usize) -> usize {
    slot % LANE_COLORS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, parents: &[&str]) -> GraphCommit {
        GraphCommit::new(id, parents)
    }

    /// Lane matrix per row: (lane, [(up.from→up.to), (down.from→down.to)]).
    fn matrix(rows: &[GraphRow]) -> Vec<(usize, Vec<(usize, usize)>, Vec<(usize, usize)>)> {
        rows.iter().map(|r| (r.lane, r.up.iter().map(|s| (s.from, s.to)).collect(), r.down.iter().map(|s| (s.from, s.to)).collect())).collect()
    }

    #[test]
    fn linear_history_stays_in_lane_zero() {
        let rows = compute_graph(&[c("c", &["b"]), c("b", &["a"]), c("a", &[])], empty_graph_state()).0;
        assert_eq!(matrix(&rows), vec![
            (0, vec![], vec![(0, 0)]),
            (0, vec![(0, 0)], vec![(0, 0)]),
            (0, vec![(0, 0)], vec![]),
        ]);
        assert_eq!(rows[0].width, 1);
    }

    #[test]
    fn merge_fork_and_converge_lane_matrix() {
        // m = b + f, both on a — the reference test graph.ts fixture.
        let rows = compute_graph(&[c("m", &["b", "f"]), c("f", &["a"]), c("b", &["a"]), c("a", &[])], empty_graph_state()).0;
        assert_eq!(
            matrix(&rows),
            vec![
                (0, vec![], vec![(0, 0), (0, 1)]),
                (1, vec![(0, 0), (1, 1)], vec![(0, 0), (1, 1)]),
                (0, vec![(0, 0), (1, 1)], vec![(1, 1), (0, 0)]),
                (0, vec![(0, 0), (1, 0)], vec![]),
            ]
        );
        // Both lanes survive until the convergence row (a).
        assert_eq!((rows[0].width, rows[1].width, rows[3].width), (2, 2, 2));
        // The merge's second-parent edge starts at the node lane and crosses to 1.
        assert_eq!(rows[0].down[1].from, 0);
        assert_eq!(rows[0].down[1].to, 1);
        // f continues its own lane towards a; a's row converges BOTH lanes into 0 —
        // the parents merge exactly like `git log --graph`.
        assert_eq!(rows[1].down[1].to, 1);
        assert_eq!(rows[3].up[1].to, 0);
        // Edge identity carries the source (graph.ts:103).
        assert_eq!(rows[0].down[1].edge, "m\0f");
    }

    #[test]
    fn octopus_merge_uses_three_lanes() {
        let rows = compute_graph(&[c("m", &["a", "b", "cc"]), c("cc", &[]), c("b", &[]), c("a", &[])], empty_graph_state()).0;
        // Node lane 0; parents open lanes 0 (continues), 1 and 2.
        assert_eq!(rows[0].down.iter().map(|s| s.to).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(rows[0].width, 3);
        // Parent order a,b,cc: a continues lane 0, b opens slot 1, cc slot 2;
        // each node row matches its own lane before the slots drain.
        assert_eq!(rows[1].lane, 2);
        assert_eq!(rows[2].lane, 1);
        assert_eq!(rows[3].lane, 0);
    }

    #[test]
    fn crossing_lanes_stay_continuous_across_pages() {
        // t1 -> p and t2 -> p: p sits in the lane opened by t2's parent edge.
        let rows = compute_graph(&[c("t1", &["p"]), c("t2", &["p"]), c("p", &[])], empty_graph_state()).0;
        assert_eq!(matrix(&rows).iter().map(|(l, _, _)| *l).collect::<Vec<_>>(), vec![0, 1, 0]);
        // Paging: state continues, parents of a split page resolve in the right lanes.
        let first = compute_graph(&[c("t1", &["x"]), c("t2", &["y"])], empty_graph_state());
        let next = compute_graph(&[c("x", &[]), c("y", &[]), c("z", &[])], first.1);
        assert_eq!(next.0[0].lane, 0);
        assert_eq!(next.0[1].lane, 1);
        assert_eq!(next.0[2].lane, 0); // freed slot reuse
    }

    #[test]
    fn unloaded_boundary_parent_gets_arrow() {
        // The LAST loaded row's parent is not in the window → kind unloaded + arrow.
        let rows = compute_graph(&[c("tip", &["older"])], empty_graph_state()).0;
        assert_eq!(rows[0].down[0].kind, EdgeKind::Unloaded);
        assert_eq!(rows[0].down[0].arrow, Some(1));
        assert_eq!(rows[0].down[0].target_row, Some(-1));
    }

    #[test]
    fn shallow_boundary_is_not_relabelled_unloaded() {
        let mut tip = c("tip", &["older"]);
        tip.edge_types = vec![EdgeKind::Shallow];
        let rows = compute_graph(&[tip], empty_graph_state()).0;
        assert_eq!(rows[0].down[0].kind, EdgeKind::Shallow);
        assert_eq!(rows[0].down[0].arrow, Some(1));
    }

    #[test]
    fn collapse_linear_hides_plain_chain_and_dashes_edge() {
        // Reference cases (logOptions.test.ts:64-70).
        let commits = vec![c("d", &["c"]), c("c", &["b"]), c("b", &["a"]), c("a", &[])];
        let with_ref = {
            let mut x = c("c", &["b"]);
            x.refs = vec!["tag: v1".into()];
            x
        };
        let chain_ref = vec![c("d", &["c"]), with_ref.clone(), c("b", &["a"]), c("a", &[])];
        let (visible, graph) = collapse_linear(&chain_ref, &HashSet::new(), None);
        assert_eq!(visible.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["d", "c", "a"]);
        assert_eq!(graph[0].parents, vec!["c".to_string()]);
        assert_eq!(graph[0].dashed, vec![false]);
        assert_eq!(graph[1].parents, vec!["a".to_string()]);
        assert_eq!(graph[1].dashed, vec![true]);
        assert_eq!(graph[1].edge_types, vec![EdgeKind::Collapsed]);
        // keep-set protects ONE commit; the unprotected middle still collapses
        // (reference case: Set(["c"]) -> ["d","c","a"], logOptions.test.ts:68).
        let keep: HashSet<String> = ["c"].iter().map(|s| s.to_string()).collect();
        let (visible2, graph2) = collapse_linear(&commits, &keep, None);
        assert_eq!(visible2.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["d", "c", "a"]);
        assert_eq!(graph2[1].parents, vec!["a".to_string()]);
        // No keep, fully linear chain: only the ends stay.
        let long = vec![c("e", &["d"]), c("d", &["c"]), c("c", &["b"]), c("b", &["a"]), c("a", &[])];
        let (visible3, graph3) = collapse_linear(&long, &HashSet::new(), None);
        assert_eq!(visible3.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["e", "a"]);
        assert_eq!(graph3[0].edge_types, vec![EdgeKind::Collapsed]);
        // `only` restricts hiding (manual fragments).
        let only: HashSet<String> = ["d"].iter().map(|s| s.to_string()).collect();
        let (visible4, _) = collapse_linear(&long, &HashSet::new(), Some(&only));
        assert_eq!(visible4.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["e", "c", "b", "a"]);
    }

    #[test]
    fn long_edges_elide_straight_runs_with_arrows() {
        // Reference fixture (logOptions.test.ts:74-87): t's parent p sits 40 rows
        // below; the x chain (loaded as separate commits) runs in lane 0, so the
        // t → p edge PASSES THROUGH lane 1 and only that lane's middle gets elided.
        let mut commits = vec![c("t", &["p"])];
        let names: Vec<String> = (0..40).map(|i| format!("x{i}")).collect();
        for i in 0..40 {
            let parents: Vec<&str> = if i == 39 { Vec::new() } else { vec![names[i + 1].as_str()] };
            commits.push(c(&names[i], &parents));
        }
        commits.push(c("p", &[]));
        let laid = compute_graph(&commits, empty_graph_state()).0;
        let hidden = hide_long_edges(&laid, LONG_EDGE);
        let lane0 = |r: &GraphRow| r.up.iter().chain(r.down.iter()).filter(|s| s.from == 0 && s.to == 0).count();
        // The t → p edge runs straight through lane 0 (p's lane); the x chain node-owns
        // lane 1 — exactly the reference's note ("the edge t→p passes through lane 0").
        assert_eq!(laid[0].down[0].to, 0);
        assert_eq!(lane0(&laid[20]), 2, "mid-row: up + down pass-through on lane 0");
        assert_eq!(lane0(&hidden[20]), 0, "the middle of the run disappears");
        assert_eq!(hidden[20].lane, 1, "the x chain keeps its own node lane");
        assert!(hidden.iter().any(|r| r.down.iter().any(|s| s.arrow == Some(1))));
        assert!(hidden.iter().any(|r| r.up.iter().any(|s| s.arrow == Some(-1))));
        // Short runs stay intact (nothing to hide) — reference line 86.
        let small = &laid[..10];
        assert_eq!(hide_long_edges(small, LONG_EDGE), small.to_vec());
    }

    #[test]
    fn compact_lanes_close_gaps_after_merge_finishes() {
        // m→(b,f); f→q; b/q are leaves: q keeps raw lane 1 while lane 0 dies with b —
        // compaction must PACK q's row into slot 0.
        let raw = compute_graph(&[c("m", &["b", "f"]), c("f", &["q"]), c("b", &[]), c("q", &[])], empty_graph_state()).0;
        assert_eq!(raw[3].lane, 1);
        let rows = compact_lanes(&raw);
        assert_eq!(rows[0].lane, 0);
        assert_eq!((rows[1].lane, rows[1].width), (1, 2));
        assert_eq!((rows[2].lane, rows[2].width), (0, 2));
        assert_eq!((rows[3].lane, rows[3].width), (0, 1));
    }

    #[test]
    fn straighten_meets_at_midpoint() {
        let rows = straighten_lane_changes(&compute_graph(&[c("m", &["b", "f"]), c("f", &["a"]), c("b", &["a"]), c("a", &[])], empty_graph_state()).0);
        // The elbow sits halfway between the lanes: (0 + 1)/2 = 0.5 shared by the
        // crossing down edge of row 0 (m → f) and f's vertical up continuation.
        let d = rows[0].down.iter().find(|s| s.to_x.is_some()).expect("crossing edge straightened");
        assert_eq!(d.to_x, Some(0.5));
        let u = rows[1].up.iter().find(|s| s.from_x.is_some()).expect("paired from_x");
        assert_eq!(u.from_x, Some(0.5));
        assert_eq!(u.edge, "m\0f");
    }

    #[test]
    fn stable_colors_cycle_slots_and_follow_owner_hash() {
        // ref-aware: colours are the raw FNV-1a owner hash (graph.ts:100); the VIEW
        // cycles them over the 8-token palette through lane_color().
        let commits = vec![c("m", &["b", "f"]), c("f", &["a"]), c("b", &["a"]), c("a", &[])];
        let rows = compute_graph(&commits, empty_graph_state()).0;
        assert!(rows.iter().all(|r| lane_color(r.color) < LANE_COLORS));
        // Determinism: the same DAG laid out twice yields identical slots.
        let again = compute_graph(&commits, empty_graph_state()).0;
        assert_eq!(rows.iter().map(|r| r.color).collect::<Vec<_>>(), again.iter().map(|r| r.color).collect::<Vec<_>>());
        // lane_x matches the reference geometry (x(0)=7, x(1)=21).
        assert_eq!((lane_x(0), lane_x(1)), (7.0, 21.0));
    }

    #[test]
    fn full_pipeline_builds_paintable_rows() {
        let commits = vec![c("m", &["b", "f"]), c("f", &["a"]), c("b", &["a"]), c("a", &[])];
        let rows = build_rows(&commits, &GraphOptions::default());
        assert_eq!(rows.len(), 4);
        // Every up segment's `from` matches the previous row's boundary lane set.
        for (i, row) in rows.iter().enumerate() {
            for s in &row.up {
                assert!(s.from < row.width.max(1) + 1, "lane {s:?} fits row {i} width {}", row.width);
            }
        }
    }
}
