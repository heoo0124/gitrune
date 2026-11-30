// @author: yangtaiwei
//! The Log tab: the commit history with its graph, as IDEA's Git log draws it.
//!
//! The graph column is a `canvas_with`: each row paints its own half-edges from the [`graph::Row`]
//! that `log` computed, so a branch is a real line converging on the commit it shares.

use rune::{El, LineCap, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::graph::{Row as GraphRow, Segment};
use crate::log::Entry;
use crate::theme::Theme;

const ROW_H: f32 = 26.0;
/// Horizontal distance between two lanes.
const LANE_W: f32 = 13.0;
/// The commit node's diameter.
const NODE_D: f32 = 7.0;
const LINE_W: f32 = 1.5;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    if let Some(error) = &app.log_error {
        return rune::col()
            .w_full()
            .h_full()
            .padding(12.0)
            .child(rune::text(error.clone()).font(TextStyle::new(12.0, 400.0)).color(t.danger));
    }
    if app.log_entries.is_empty() {
        return rune::col()
            .w_full()
            .h_full()
            .center()
            .child(rune::text("No commits").font(TextStyle::new(12.0, 400.0)).color(t.fg_muted));
    }

    let mut list = rune::col().w_full().py(2.0);
    for (i, entry) in app.log_entries.iter().enumerate() {
        list = list.child(commit_row(app, t, i, entry));
    }

    rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list)
}

fn commit_row(app: &App, t: &Theme, i: usize, entry: &Entry) -> El {
    let focused = i == app.log_selected;
    let width = entry.row.width.max(1);

    // The graph cell. `canvas_with` hands the closure the cell's measured size, so the lanes are
    // placed from the row height rather than from a constant.
    let row = entry.row.clone();
    let colors: Vec<rune::Color> = (0..8).map(|n| lane_color(n, t)).collect();
    let graph =
        rune::canvas_with(move |size, _scale| paint(&row, width, &colors, size)).w(width as f32 * LANE_W).h(ROW_H);

    let mut line = rune::row()
        .key(format!("commit-{i}"))
        .w_full()
        .h(ROW_H)
        .pl(6.0)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .fill(if focused { t.bg_selected } else { t.bg_elev })
        .cursor(rune::Cursor::Pointer)
        .on_press(move |app: &mut App| app.select_commit(i))
        .child(graph);

    // Branch and tag labels, as `git log --decorate` shows them.
    for name in entry.refs.iter().take(3) {
        line = line.child(ref_chip(name, t));
    }

    line.child(
        rune::text(entry.summary.clone())
            .font(TextStyle::new(12.0, if focused { 500.0 } else { 400.0 }))
            .color(if focused { t.fg_strong } else { t.fg })
            .truncate(),
    )
    .child(rune::el().grow(1.0))
    .child(rune::text(entry.author.clone()).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted))
    .child(rune::text(entry.date.clone()).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted))
    .child(rune::text(entry.short_id.clone()).font(TextStyle::new(11.0, 500.0)).color(t.vcs_modified))
}

/// A branch or tag label: a rounded pill in the accent for `HEAD`, a muted one otherwise.
fn ref_chip(name: &str, t: &Theme) -> El {
    let is_head = name.starts_with("HEAD");
    let (bg, fg) = if is_head { (t.accent, t.fg_strong) } else { (t.bg_popup, t.vcs_added) };
    rune::row()
        .h(16.0)
        .px(5.0)
        .items_center()
        .radius(3.0)
        .fill(bg)
        .child(rune::text(name.to_string()).font(TextStyle::new(10.0, 500.0)).color(fg))
}

/// One of the eight lane colours, cycling so neighbouring lanes never match.
fn lane_color(n: usize, t: &Theme) -> rune::Color {
    // GitRune's own palette, in the order a graph reads best: blue, green, salmon, then the
    // muted greys so a busy graph still looks calm.
    match n % 8 {
        0 => t.vcs_modified,
        1 => t.vcs_added,
        2 => t.vcs_untracked,
        3 => t.warning,
        4 => t.link,
        5 => t.success,
        6 => t.fg_secondary,
        _ => t.danger,
    }
}

/// Paints one row's graph: the half-edges, then the commit's node on top.
///
/// The node sits at the row's vertical middle. An `up` segment runs from the row's top edge to
/// the node's height in its destination lane; a `down` segment runs from the node's height to
/// the bottom edge. Drawing them as straight lines between those points gives the elbows a
/// graph needs when a lane shifts.
fn paint(row: &GraphRow, width: usize, colors: &[rune::Color], size: [f32; 2]) -> rune::Shape {
    let [w, h] = size;
    let mid = h / 2.0;
    // Centre the lane block in the cell, so a narrow row does not hug the left edge.
    let x = |lane: usize| {
        let total = width as f32 * LANE_W;
        (w - total) / 2.0 + lane as f32 * LANE_W + LANE_W / 2.0
    };

    let mut shape = rune::Shape::default();
    for s in &row.up {
        shape = elbow(shape, *s, x, 0.0, mid, colors);
    }
    for s in &row.down {
        shape = elbow(shape, *s, x, mid, h, colors);
    }

    let (cx, cy) = (x(row.lane), mid);
    let r = NODE_D / 2.0;
    shape = shape.rounded_rect([cx - r, cy - r, NODE_D, NODE_D], r, colors[row.color % colors.len()]);
    shape
}

/// One segment of a half-edge: straight down when the lane does not change, an elbow otherwise.
fn elbow(
    shape: rune::Shape,
    s: Segment,
    x: impl Fn(usize) -> f32,
    y0: f32,
    y1: f32,
    colors: &[rune::Color],
) -> rune::Shape {
    let color = colors[s.color % colors.len()];
    if s.dashed {
        // A dashed edge marks a link that skips hidden commits. Drawing it as a short dash in
        // the gap keeps the distinction visible without a dash-pattern API here.
        let mid = (y0 + y1) / 2.0;
        return shape.line([x(s.from), y0], [x(s.from), mid - 2.0], LINE_W, LineCap::Round, color).line(
            [x(s.to), mid + 2.0],
            [x(s.to), y1],
            LINE_W,
            LineCap::Round,
            color,
        );
    }
    if s.from == s.to || (y1 - y0).abs() < 0.01 {
        return shape.line([x(s.from), y0], [x(s.to), y1], LINE_W, LineCap::Round, color);
    }
    // Vertical to the half's far end, then across: an elbow at that end reads as the line
    // entering the node from its own column.
    let (a, b) = (x(s.from), x(s.to));
    let corner = if y0 < y1 { y1 } else { y0 };
    shape.line([a, y0], [a, corner], LINE_W, LineCap::Round, color).line(
        [a, corner],
        [b, corner],
        LINE_W,
        LineCap::Round,
        color,
    )
}
