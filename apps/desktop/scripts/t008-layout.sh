#!/usr/bin/env bash
# T-008 acceptance: build the three-pane layout probe bin, run its headless layout/TabStrip
# assertions, render the T2 evidence (screenshot + element tree), then print and verify the
# pane rects, viewport, warnings, active tabs and snapshot size. Exits 0 only when all pass.
set -uo pipefail

cd "$(dirname "$0")/.."

fail() {
    echo "t008-layout: FAILED: $*" >&2
    exit 1
}

echo "==> cargo build --bin t008_layout"
cargo build --bin t008_layout || fail "cargo build --bin t008_layout"

echo "==> cargo test --bin t008_layout -- --nocapture"
cargo test --bin t008_layout -- --nocapture || fail "cargo test --bin t008_layout"

echo "==> ./target/debug/t008_layout --snap /tmp/t008-layout.png --size 1200x800"
./target/debug/t008_layout --snap /tmp/t008-layout.png --size 1200x800 || fail "--snap /tmp/t008-layout.png"

echo "==> ./target/debug/t008_layout --tree /tmp/t008-layout-tree.json --size 1200x800"
./target/debug/t008_layout --tree /tmp/t008-layout-tree.json --size 1200x800 || fail "--tree /tmp/t008-layout-tree.json"

echo "==> verify /tmp/t008-layout-tree.json and /tmp/t008-layout.png"
python3 - <<'PY' || fail "tree/png verification"
import json
import struct

TREE = "/tmp/t008-layout-tree.json"
PNG = "/tmp/t008-layout.png"
W, H = 1200.0, 800.0

with open(TREE) as f:
    tree = json.load(f)

els = tree["elements"]
viewport = tree.get("viewport")
warnings = tree.get("warnings")
print("viewport:", viewport)
print("warnings:", warnings)


def el(key):
    for e in els:
        if e.get("key") == key:
            return e
    raise AssertionError(f"missing element keyed {key!r}")


def rect(key):
    return el(key)["rect"]


assert viewport == [W, H], f"viewport must be [{W}, {H}], got {viewport}"
assert warnings == [], f"warnings must be [], got {warnings}"

keys = ("layout-root", "pane-left", "pane-center", "pane-bottom")
rects = {k: rect(k) for k in keys}
for k in keys:
    print(f"{k}: rect={rects[k]}")
for k in ("split-center-bottom", "center-tabs", "bottom-tabs", "center-content", "bottom-content"):
    print(f"{k}: rect={rect(k)}")

root, left, center, bottom = (rects[k] for k in keys)


def inside(r):
    return (
        r[0] >= 0.0
        and r[1] >= 0.0
        and r[0] + r[2] <= W + 0.5
        and r[1] + r[3] <= H + 0.5
        and r[2] > 0.0
        and r[3] > 0.0
    )


def overlap(a, b):
    w = min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0])
    h = min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1])
    return max(0.0, w) * max(0.0, h)


assert abs(root[0]) < 0.01 and abs(root[1]) < 0.01, f"layout-root must start at (0, 0): {root}"
assert abs(root[2] - W) < 0.5 and abs(root[3] - H) < 0.5, f"layout-root must fill {W}x{H}: {root}"
for k, r in rects.items():
    assert inside(r), f"{k} must be inside the {W}x{H} window with non-zero size: {r}"

# Left sidebar: flush to the leading edge, sane width, never more than 40% of the window.
assert abs(left[0]) < 0.01, f"pane-left.x must be 0: {left}"
assert 150.0 <= left[2] <= 420.0, f"pane-left.w must be in 150..=420: {left}"
assert left[2] <= W * 0.4, f"pane-left.w must be <= 40% of {W}: {left}"

# Right column: centre over bottom, both starting at/after the sidebar's trailing edge.
assert center[0] >= left[0] + left[2] - 1.0, f"pane-center must not overlap sidebar: left={left} center={center}"
assert center[2] > 500.0, f"pane-center.w must be > 500: {center}"
assert bottom[0] >= left[0] + left[2] - 1.0, f"pane-bottom must sit in the right region: left={left} bottom={bottom}"
assert bottom[2] > 500.0, f"pane-bottom.w must be > 500: {bottom}"
assert bottom[1] >= center[1] + center[3] - 1.0, f"pane-bottom must start at/below centre's bottom: center={center} bottom={bottom}"
assert abs(bottom[1] + bottom[3] - H) <= 1.0, f"pane-bottom must reach the window bottom (~{H}): {bottom}"

# Pairwise disjoint: no positive overlap area between any two panes.
for a, b in ((left, center), (left, bottom), (center, bottom)):
    area = overlap(a, b)
    assert area <= 0.01, f"panes overlap by {area}pt^2: {a} vs {b}"

# Kit Sidebar content in the left pane: seven role=listitem rows under pane-left.
rows = [e for e in els if e.get("role") == "listitem" and "/pane-left/" in e.get("path", "")]
labels = [e.get("label") for e in rows]
print("sidebar rows:", labels)
assert len(rows) == 7, f"expected 7 SidebarRows under pane-left, got {len(rows)}"
assert all(r["rect"][2] > 0.0 and r["rect"][3] > 0.0 for r in rows), "every sidebar row must be laid out"

# Both strips are kit TabStrips (role=tablist) inside their pane; the active tabs and the
# keyed content lines agree.
for pane_key, list_label in (("pane-center", "Open editors"), ("pane-bottom", "Bottom panel")):
    lists = [e for e in els if e.get("role") == "tablist" and e.get("label") == list_label]
    assert len(lists) == 1, f"expected one tablist labelled {list_label!r}, got {len(lists)}"
    assert f"/{pane_key}/" in lists[0]["path"], f"tablist {list_label!r} not under {pane_key}: {lists[0]['path']}"


def tab_title(tab_id):
    slot = el("t-" + tab_id)
    needle = f"/t-{tab_id}/"
    for e in els:
        if needle in e.get("path", "") and e.get("key") == "label" and e.get("text") is not None:
            # The kit isolates a tab title for bidi: strip U+2068 FSI / U+2069 PDI.
            return slot, e["text"].replace("\u2068", "").replace("\u2069", "")
    raise AssertionError(f"no title text under tab t-{tab_id}")


for tab_id, title, strip in (("welcome", "Welcome", "centre"), ("git", "Git", "bottom")):
    slot, text = tab_title(tab_id)
    assert slot.get("role") == "tab", f"t-{tab_id} role: {slot.get('role')}"
    assert slot.get("label") == title, f"t-{tab_id} label: {slot.get('label')}"
    assert slot.get("itemSelected") is True, f"t-{tab_id} must be the active {strip} tab"
    assert text == title, f"t-{tab_id} title text: {text!r}"
    print(f"active {strip} tab: t-{tab_id} label={slot.get('label')!r} selected={slot.get('itemSelected')} title_text={text!r}")

center_text = el("center-content").get("text")
bottom_text = el("bottom-content").get("text")
print("center-content:", repr(center_text))
print("bottom-content:", repr(bottom_text))
assert center_text == "Welcome", f"center-content must be 'Welcome', got {center_text!r}"
assert bottom_text == "Git", f"bottom-content must be 'Git', got {bottom_text!r}"

# PNG: signature + IHDR; the default --scale 2 renders the 1200x800 viewport at 2400x1600.
with open(PNG, "rb") as f:
    head = f.read(24)
assert head[:8] == b"\x89PNG\r\n\x1a\n", f"{PNG} is not a PNG"
pw, ph = struct.unpack(">II", head[16:24])
print(f"snapshot: {PNG} {pw}x{ph}px (viewport {W:.0f}x{H:.0f}pt at 2x)")
assert (pw, ph) == (int(W) * 2, int(H) * 2), f"snapshot size {pw}x{ph} != {int(W) * 2}x{int(H) * 2}"

print("t008-layout: all tree/png checks passed")
PY

echo "T-008 acceptance: PASS"
exit 0
