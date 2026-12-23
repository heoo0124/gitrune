#!/usr/bin/env bash
# T-103 acceptance: the three-pane workbench shell (M1 step 3 frame).
#
# Builds the library and the `gitrune-desktop` binary, runs the library unit tests, then drives
# the real binary headlessly with `--open <repo>` + `--snap` / `--tree` against a throwaway
# recents directory and a throwaway committed git repository:
#   * the workbench is the kit three-pane shell (SplitView sidebar + SplitPane centre/bottom +
#     TabStrip bottom panel) under a top bar carrying title, branch, root path;
#   * the tree must show `workbench-root`, `pane-left`, `pane-center`, `pane-bottom`,
#     `bottom-tabs`, `t-git`/`t-commit`/`t-log`, `bottom-content`, `workbench-branch`,
#     `workbench-root-path`, `workbench-title`, with no `welcome-root` and no warnings;
#   * the panes must sit where the layout contract says: left sidebar flush at x=0 (180..420
#     wide), centre and bottom in the right column, bottom reaching the 24pt status bar's top
#     (V4 S6-1: the status bar owns the window's bottom row).
# Finally the T-102 welcome acceptance script is re-run as a regression and must still pass.
#
# The old Tauri app uses `dev.gitrune.app` and this rune app its own, separate
# `dev.gitrune.rune` data dir; nothing here touches either real one:
# every run points `GITRUNE_RECENTS_DIR` at a fresh temporary directory.
set -uo pipefail

cd "$(dirname "$0")/.."

BIN=./target/debug/gitrune-desktop
TMP=$(mktemp -d /tmp/t103.XXXXXX)
SNAP=/tmp/t103-workbench.png
TREE=/tmp/t103-workbench-tree.json

cleanup() {
    rm -rf "$TMP"
}
trap cleanup EXIT

fail() {
    echo "t103-workbench: FAILED: $*" >&2
    exit 1
}

echo "==> cargo build --lib"
cargo build --lib 2>&1 | tail -2 || fail "cargo build --lib"

echo "==> cargo build --bin gitrune-desktop"
cargo build --bin gitrune-desktop 2>&1 | tail -2 || fail "cargo build --bin gitrune-desktop"

echo "==> cargo test --lib"
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -22
[ "${PIPESTATUS[0]}" -eq 0 ] || fail "cargo test --lib"

[ -x "$BIN" ] || fail "$BIN is missing or not executable"

echo
echo "==> temporary repository + recents directory in $TMP"
mkdir -p "$TMP/repo-t103" || fail "mkdir $TMP/repo-t103"
git init -q -b main "$TMP/repo-t103" || fail "git init repo-t103"
(
    cd "$TMP/repo-t103" || exit 1
    echo t103 > a.txt
    git -c user.name=T -c user.email=t@e add a.txt || exit 1
    git -c user.name=T -c user.email=t@e commit -q -m init || exit 1
) || fail "first commit in repo-t103"

export GITRUNE_RECENTS_DIR="$TMP/recents"
[ "$GITRUNE_RECENTS_DIR" = "$TMP/recents" ] || fail "GITRUNE_RECENTS_DIR was not exported"

echo
echo "==> workbench: --open repo-t103 --snap $SNAP --size 1200x800"
"$BIN" --open "$TMP/repo-t103" --snap "$SNAP" --size 1200x800 > "$TMP/snap.log" 2>&1 \
    || { tail -20 "$TMP/snap.log"; fail "--snap $SNAP"; }
file "$SNAP"

echo "==> workbench: --open repo-t103 --tree $TREE --size 1200x800"
"$BIN" --open "$TMP/repo-t103" --tree "$TREE" --size 1200x800 > "$TMP/tree.log" 2>&1 \
    || { tail -20 "$TMP/tree.log"; fail "--tree $TREE"; }

echo
echo "==> assertions"
T103_TMP="$TMP" T103_SNAP="$SNAP" python3 - "$TREE" <<'PY' || fail "tree assertions"
import json
import os
import struct
import sys

tree_path = sys.argv[1]
tmp = os.environ["T103_TMP"]
snap = os.environ["T103_SNAP"]
repo = os.path.join(tmp, "repo-t103")
W, H = 1200.0, 800.0

with open(tree_path, encoding="utf-8") as f:
    tree = json.load(f)
els = tree["elements"]
viewport = tree.get("viewport")
warnings = tree.get("warnings")
print(f"tree: title={tree.get('title')!r} viewport={viewport} warnings={warnings} elements={len(els)}")
assert tree["title"] == "GitRune", f"title={tree['title']!r}"
assert viewport == [W, H], f"viewport must be [{W}, {H}], got {viewport!r}"
assert warnings == [], f"warnings must be [], got {warnings!r}"


def with_key(key):
    return [e for e in els if e.get("key") == key]


def el(key):
    hits = with_key(key)
    assert hits, f"missing element keyed {key!r}"
    return hits[0]


def rect(key):
    return el(key)["rect"]


required = (
    "workbench-root",
    "pane-left",
    "pane-center",
    "pane-bottom",
    "bottom-tabs",
    "t-git",
    "t-commit",
    "t-log",
    "changes-list",
    "workbench-branch",
    "workbench-root-path",
    "workbench-title",
)
for key in required:
    assert with_key(key), f"missing element keyed {key!r}"
assert not with_key("welcome-root"), "welcome-root must not be on the workbench tree"

root, left, center, bottom = (rect(k) for k in ("workbench-root", "pane-left", "pane-center", "pane-bottom"))
fmt = lambda r: "[" + ", ".join(f"{v:.2f}" for v in r) + "]"
for name, r in (("workbench-root", root), ("pane-left", left), ("pane-center", center), ("pane-bottom", bottom)):
    print(f"  {name}: rect={fmt(r)}")
for name in ("workbench-topbar", "bottom-tabs", "split-center-bottom"):
    if with_key(name):
        print(f"  {name}: rect={fmt(rect(name))}")


def overlap(a, b):
    w = min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0])
    h = min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1])
    return max(0.0, w) * max(0.0, h)


# Root fills the 1200x800 viewport.
assert abs(root[0]) < 0.5 and abs(root[1]) < 0.5, f"workbench-root must start at (0, 0): {root}"
assert abs(root[2] - W) < 0.5 and abs(root[3] - H) < 0.5, f"workbench-root must fill {W}x{H}: {root}"

# Left sidebar flush at x=0, width in 180..420, body height (~764pt below the 36pt top bar).
assert abs(left[0]) < 0.5, f"pane-left.x must be ~0: {left}"
assert 180.0 <= left[2] <= 420.0, f"pane-left.w must be in 180..=420: {left}"
assert left[3] >= 700.0, f"pane-left.h must span the workbench body (~764): {left}"

# Right column: centre above bottom, bottom flush with the status bar's top edge (±1.5pt).
assert center[0] >= left[0] + left[2] - 1.0, f"pane-center must start at/after the sidebar edge: left={left} center={center}"
assert center[2] > 500.0, f"pane-center.w must be > 500: {center}"
assert center[3] > 300.0, f"pane-center.h must be > 300: {center}"
assert abs(bottom[0] - center[0]) <= 1.0, f"pane-bottom must share pane-center.x: center={center} bottom={bottom}"
assert abs(bottom[2] - center[2]) <= 1.0, f"pane-bottom must share pane-center.w: center={center} bottom={bottom}"
assert bottom[3] > 100.0, f"pane-bottom.h must be > 100: {bottom}"
assert bottom[1] >= center[1] + center[3] - 1.0, f"pane-bottom must start at/below centre's bottom: center={center} bottom={bottom}"
# V4 S6-1: the 24pt status bar owns the bottom row -- pane-bottom reaches the bar's top edge
# (~776) instead of the window bottom (~800). Same contract as the lib test
# workbench_has_three_non_overlapping_panes (src/app.rs): the pane ends at status-bar.y and the
# bar itself is the row that touches the window bottom.
if with_key("status-bar"):
    bar = rect("status-bar")
    print(f"  status-bar: rect={fmt(bar)}")
    assert abs(bottom[1] + bottom[3] - bar[1]) <= 1.5, f"pane-bottom must reach the status-bar top (~{bar[1]:.1f}): {bottom} bar={bar}"
    assert abs(bar[1] - (H - 24.0)) <= 2.0, f"status-bar.top must be ~{H - 24.0:.1f}: {bar}"
    assert abs(bar[1] + bar[3] - H) <= 1.0 and bar[3] >= 20.0, f"status-bar must own the window bottom row (bottom ~{H}): {bar}"
else:
    # The bar is not in this tree: keep the 776 expectation as a plain constant.
    assert abs(bottom[1] + bottom[3] - (H - 24.0)) <= 2.0, f"pane-bottom must reach the status-bar top (~{H - 24.0:.1f}): {bottom}"
    # V4 S6-1: the 24pt status bar owns the bottom row

# Pairwise disjoint panes.
for a, b in ((left, center), (left, bottom), (center, bottom)):
    area = overlap(a, b)
    assert area < 0.01, f"panes overlap by {area}pt^2: {a} vs {b}"

# Bottom panel tabs are live kit tabs; the strip sits inside pane-bottom. The TabStrip's own El is
# the outer `bottom-tabs` group; its inner `bottom-tabs-list` is the kit tablist (role="tablist").
strip = el("bottom-tabs")
assert "/workbench-root/workbench-body/" in strip["path"], f"bottom-tabs outside the workbench body: {strip['path']}"
assert "/pane-bottom/" in strip["path"], f"bottom-tabs must be mounted in pane-bottom: {strip['path']}"
tablist = el("bottom-tabs-list")
assert tablist["role"] == "tablist", f"bottom-tabs-list role={tablist['role']!r}"
assert tablist["label"] == "Bottom panel", f"bottom-tabs-list label={tablist['label']!r}"
# V4 S8 renamed the Git tab to "Local Changes" (src/app.rs TabItem::new("git", "Local Changes")).
for tab_id, title in (("git", "Local Changes"), ("commit", "Commit"), ("log", "Log")):
    slot = el(f"t-{tab_id}")
    assert slot["role"] == "tab", f"t-{tab_id} role={slot['role']!r}"
    assert slot["label"] == title, f"t-{tab_id} label={slot['label']!r}"
assert el("t-git").get("itemSelected") is True, "t-git must start selected"
assert not el("t-commit").get("itemSelected"), "t-commit must start unselected"
# (T-105) the git tab now shows the changes list (changes-list / changes-empty) instead of bottom-content.

# Top bar: title "GitRune", branch "Branch: main", root path.
assert el("workbench-title")["text"] == "GitRune", f"workbench-title={el('workbench-title')['text']!r}"
all_texts = [e.get("text") for e in els if e.get("text") is not None]
branch_texts = [e.get("text") for e in els if e.get("text") is not None and "Branch:" in e["text"]]
assert any(t == "Branch: main" for t in branch_texts), f"no 'Branch: main' text: {branch_texts}"
assert any(repo in t for t in all_texts), f"repo path {repo!r} missing from texts: {all_texts}"
assert repo in (el("workbench-root-path").get("text") or ""), f"workbench-root-path={el('workbench-root-path').get('text')!r}"

# Snapshot: real PNG, 1200x800 @2x -> 2400x1600.
with open(snap, "rb") as f:
    head = f.read(24)
assert head[:8] == b"\x89PNG\r\n\x1a\n", f"{snap} is not a PNG"
pw, ph = struct.unpack(">II", head[16:24])
print(f"snapshot: {snap} {pw}x{ph}px (viewport {W:.0f}x{H:.0f}pt at 2x)")
assert (pw, ph) == (int(W) * 2, int(H) * 2), f"snapshot size {pw}x{ph} != {int(W) * 2}x{int(H) * 2}"

print("T103 acceptance: PASS")
PY

# Regressions run one level deep: when this script is itself invoked as a regression by another
# acceptance script, GITRUNE_NO_REGRESSIONS=1 is set and the block below is skipped (otherwise
# every script would re-run every other script and the runs would cascade exponentially).
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo
    echo "==> regression: T-102 welcome acceptance"
    GITRUNE_NO_REGRESSIONS=1 bash scripts/t102-welcome.sh > "$TMP/t102.log" 2>&1
    T102_EXIT=$?
    echo "t102 exit=$T102_EXIT"
    if [ "$T102_EXIT" -ne 0 ]; then
        tail -30 "$TMP/t102.log"
        fail "T-102 welcome regression failed (exit $T102_EXIT)"
    fi
    tail -3 "$TMP/t102.log"
fi

echo
echo "T103 acceptance: PASS"
exit 0
