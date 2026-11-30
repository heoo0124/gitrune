// @author: yangtaiwei
//! The Log tab: the commit history with its graph, as IDEA's Git log draws it.
//!
//! The graph column is a `canvas_with`: each row paints its own half-edges from the [`graph::Row`]
//! that `log` computed, so a branch is a real line converging on the commit it shares.

use opencode_code_view::diff::DiffViewer;
use opencode_ui::palette::pal;
use rune::{El, LineCap, PointerPress, TextStyle, Tx};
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

/// The Log tab: the commit list beside the focused commit's changes, as IDEA's Log window has
/// the table and its details side by side.
pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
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

    // The file filter, when one is on: which file's history this is, and a way back to the
    // whole branch.
    let mut table = rune::col().w(520.0).h_full();
    if let Some(path) = &app.log_path {
        table = table.child(
            rune::row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                .child(rune::text("History of ").font(TextStyle::new(11.5, 400.0)).color(t.fg_muted))
                .child(rune::text(path.clone()).font(TextStyle::new(11.5, 500.0)).color(t.fg).truncate())
                .child(rune::el().grow(1.0))
                .child(
                    rune_kit::Button::new("Show All")
                        .variant(rune_kit::ButtonVariant::Ghost)
                        .control_size(rune_kit::ControlSize::Small)
                        .on_press(|app: &mut App| app.clear_file_history())
                        .build(k)
                        .key("log-show-all"),
                ),
        );
    }
    let table = table
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list));

    // The commit list beside the focused commit's changes, as IDEA's Log window has the table
    // and its details side by side.
    rune::row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_stretch()
        .child(table)
        .child(rune::el().w(1.0).h_full().fill(t.border))
        .child(details(app, t, k))
}

/// The focused commit's message and changes.
fn details(app: &App, t: &Theme, k: &Kit) -> El {
    let Some(entry) = app.log_entries.get(app.log_selected) else {
        return rune::col().w_full().grow(1.0);
    };

    // The subject, then the rest of the message when it has one, then who and when.
    let mut head = rune::col()
        .w_full()
        .px(12.0)
        .pt(10.0)
        .pb(6.0)
        .gap(2.0)
        .child(rune::text(entry.summary.clone()).font(TextStyle::new(13.0, 600.0)).color(t.fg_strong).truncate());
    let body_text: String = entry.message.lines().skip(1).collect::<Vec<_>>().join("\n");
    if !body_text.trim().is_empty() {
        head = head.child(
            rune::text(body_text.trim().to_string()).font(TextStyle::new(11.5, 400.0)).color(t.fg_secondary).truncate(),
        );
    }
    head = head.child(
        rune::text(format!("{}  ·  {}  ·  {}", entry.author, entry.date, entry.short_id))
            .font(TextStyle::new(11.0, 400.0))
            .color(t.fg_muted),
    );

    let changed = if let Some(error) = &app.log_details_error {
        empty_line(error, t, true)
    } else if let Some(details) = &app.log_details {
        if details.file_count == 0 {
            empty_line("This commit changed no files", t, false)
        } else {
            let _ = k;
            // `DiffViewer` already draws a header per file with its own counts, so the changed
            // files and their diffs are one view rather than a list beside a diff.
            let p = pal(true);
            DiffViewer::new("commit-diff", |app: &App| app.commit_diff(), |app: &mut App| app.commit_diff_mut())
                .sticky_headers(true)
                .whole(true)
                .build(app, p)
        }
    } else {
        empty_line("Reading the commit…", t, false)
    };

    rune::col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(head)
        .child(rune::el().w_full().h(1.0).fill(t.border))
        .child(rune::col().w_full().grow(1.0).min_h(0.0).child(changed))
}

fn empty_line(message: &str, t: &Theme, danger: bool) -> El {
    rune::col().w_full().grow(1.0).center().child(
        rune::text(message.to_string()).font(TextStyle::new(12.0, 400.0)).color(if danger {
            t.danger
        } else {
            t.fg_muted
        }),
    )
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
        // A secondary press picks the commit and opens its menu, as the change list does.
        .on_secondary_press(move |app: &mut App, p: PointerPress, _tx: &mut Tx| {
            app.select_commit(i);
            app.open_log_menu(p);
        })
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
