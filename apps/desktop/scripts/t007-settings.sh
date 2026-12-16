#!/usr/bin/env bash
# T-007 acceptance: build the settings-page probe bin, run its headless tests (nav, category
# switching, right-hand controls, live theme switch), render the screenshot + element tree, then
# verify the tree: title, viewport, warnings, six categories inside `settings-nav`, the
# `settings-content` column, and `t007-root`'s fill against `--bg-app` parsed from
# src/styles/tokens.css. Exits 0 only when everything passes.
set -uo pipefail

cd "$(dirname "$0")/.."

fail() {
    echo "t007-settings: FAILED: $*" >&2
    exit 1
}

echo "==> cargo build --bin t007_settings"
cargo build --bin t007_settings || fail "cargo build --bin t007_settings"

echo "==> cargo test --bin t007_settings -- --nocapture"
cargo test --bin t007_settings -- --nocapture 2>&1 | tee /tmp/t007-test.log | tail -30 || fail "cargo test --bin t007_settings"

echo "==> ./target/debug/t007_settings --snap /tmp/t007-settings.png --size 1100x720"
./target/debug/t007_settings --snap /tmp/t007-settings.png --size 1100x720 > /tmp/t007-snap.log 2>&1 || { tail -20 /tmp/t007-snap.log; fail "--snap /tmp/t007-settings.png"; }

echo "==> ./target/debug/t007_settings --tree /tmp/t007-settings-tree.json --size 1100x720"
./target/debug/t007_settings --tree /tmp/t007-settings-tree.json --size 1100x720 > /tmp/t007-tree.log 2>&1 || { tail -20 /tmp/t007-tree.log; fail "--tree /tmp/t007-settings-tree.json"; }

echo "==> verify /tmp/t007-settings-tree.json and /tmp/t007-settings.png"
python3 - <<'PY' || fail "tree/png verification"
import json
import re
import struct

CSS = "../../src/styles/tokens.css"
TREE = "/tmp/t007-settings-tree.json"
PNG = "/tmp/t007-settings.png"
W, H = 1100.0, 720.0
CATEGORIES = ["Appearance", "Editor", "Git", "Version Control", "Terminal", "Tools"]

with open(CSS, encoding="utf-8") as f:
    raw = f.read()

# Parse the first bare `:root { ... }` block (the dark Islands theme) for --bg-app.
stripped = re.sub(r"/\*.*?\*/", "", raw, flags=re.S)
start = stripped.find(":root {")
assert start >= 0, "no bare :root { block in tokens.css"
block = stripped[start + len(":root {"):]
block = block[:block.find("}")]
m = re.search(r"--bg-app\s*:\s*(#[0-9a-fA-F]{3,8})\s*;", block)
assert m, "--bg-app missing from the first :root block"
bg_app = m.group(1).lower()
if len(bg_app) == 4:
    bg_app = "#" + "".join(ch * 2 for ch in bg_app[1:]) + "ff"
elif len(bg_app) == 7:
    bg_app = bg_app + "ff"
assert len(bg_app) == 9, f"unexpected --bg-app hex: {bg_app}"
print(f"tokens.css --bg-app: {bg_app}")

with open(TREE, encoding="utf-8") as f:
    tree = json.load(f)

els = tree["elements"]
title = tree.get("title")
viewport = tree.get("viewport")
warnings = tree.get("warnings")
print("title:", repr(title))
print("viewport:", viewport)
print("warnings:", warnings)


def el(key):
    for e in els:
        if e.get("key") == key and not e.get("exiting"):
            return e
    raise AssertionError(f"missing element keyed {key!r}")


assert title == "GitRune", f"title must be 'GitRune', got {title!r}"
assert viewport == [W, H], f"viewport must be [{W}, {H}], got {viewport}"
assert warnings == [], f"warnings must be [], got {warnings}"

nav = el("settings-nav")
content = el("settings-content")
root = el("t007-root")
print(f"t007-root.rect={root['rect']} fill={root.get('fill')}")
print(f"settings-nav.rect={nav['rect']} role={nav.get('role')}")
print(f"settings-content.rect={content['rect']} role={content.get('role')}")
assert root["rect"][0] == 0.0 and root["rect"][1] == 0.0, f"t007-root must start at (0,0): {root['rect']}"
assert root["rect"][2] == W and root["rect"][3] == H, f"t007-root must be {W}x{H}: {root['rect']}"
assert nav["rect"][2] > 0.0 and nav["rect"][3] > 0.0, f"settings-nav must be laid out: {nav['rect']}"
assert content["rect"][2] > 0.0 and content["rect"][3] > 0.0, f"settings-content must be laid out: {content['rect']}"
assert nav["rect"][0] + nav["rect"][2] <= content["rect"][0] + 1.0, "nav must sit left of content"

# `t007-root`'s fill is tokens.css --bg-app (the GitRune Islands Dark page colour).
root_fill = (root.get("fill") or "").lower()
print(f"t007-root fill={root_fill} expected --bg-app={bg_app}")
assert root_fill == bg_app, f"t007-root fill must be tokens.css --bg-app {bg_app}, got {root_fill!r}"

# Kit Sidebar: six role=listitem rows inside settings-nav, labelled with the six categories,
# with the first (Appearance) selected.
nav_prefix = nav["path"] + "/"
rows = [e for e in els if e.get("role") == "listitem" and e.get("path", "").startswith(nav_prefix) and not e.get("exiting")]
row_labels = [r.get("label") for r in rows]
print("nav rows:", row_labels)
assert row_labels == CATEGORIES, f"nav rows must be {CATEGORIES}, got {row_labels}"
for r, name in zip(rows, CATEGORIES):
    assert r["rect"][2] > 0.0 and r["rect"][3] > 0.0, f"nav row {name!r} must be laid out: {r['rect']}"
selected = [r.get("label") for r in rows if r.get("itemSelected")]
print("nav selected:", selected)
assert selected == ["Appearance"], f"Appearance must be the default selection, got {selected}"

# Every category title also appears as visible text under settings-nav.
nav_texts = [e.get("text") for e in els if e.get("path", "").startswith(nav_prefix) and e.get("text") is not None]
for name in CATEGORIES:
    assert name in nav_texts, f"category text {name!r} missing under settings-nav: {nav_texts}"

# Right column: the Appearance group with the theme toggle button and its kit controls.
content_prefix = content["path"] + "/"
content_texts = [e.get("text") for e in els if e.get("path", "").startswith(content_prefix) and e.get("text") is not None]
print("settings-content texts:", content_texts)
for key in ("settings-title", "btn-theme-next", "chk-use-accent", "sw-reduce-motion"):
    e = el(key)
    assert e.get("path", "").startswith(content_prefix), f"{key} must live under settings-content: {e.get('path')}"
    assert e["rect"][2] > 0.0 and e["rect"][3] > 0.0, f"{key} must be laid out: {e['rect']}"
for expected in ("Settings", "Appearance", "Theme: Islands Dark"):
    assert expected in content_texts, f"missing {expected!r} in settings-content: {content_texts}"

# PNG: signature + IHDR; the default --scale 2 renders 1100x720 at 2200x1440.
with open(PNG, "rb") as f:
    head = f.read(24)
assert head[:8] == b"\x89PNG\r\n\x1a\n", f"{PNG} is not a PNG"
pw, ph = struct.unpack(">II", head[16:24])
print(f"snapshot: {PNG} {pw}x{ph}px (viewport {W:.0f}x{H:.0f}pt at 2x)")
assert (pw, ph) == (int(W) * 2, int(H) * 2), f"snapshot size {pw}x{ph} != {int(W) * 2}x{int(H) * 2}"

print("t007-settings: all tree/png checks passed")
PY

echo "T007 acceptance: PASS"
exit 0
