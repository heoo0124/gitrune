#!/usr/bin/env bash
# T-004 acceptance: build the desktop lib and the theme probe, run its structural tests, render the
# swatch screenshot + element tree, then independently parse src/styles/tokens.css' first :root
# block and compare every direct #hex declaration against the rendered `swatch-*` element fills.
# Exits 0 only when the tests pass, the tree is warning-free, and >= 24 swatches match with 0
# mismatches.
set -uo pipefail

cd "$(dirname "$0")/.."

fail() {
    echo "t004-theme: FAILED: $*" >&2
    exit 1
}

echo "==> cargo build --lib"
cargo build --lib 2>&1 | tail -3 || fail "cargo build --lib"

echo "==> cargo build --bin t004_theme"
cargo build --bin t004_theme 2>&1 | tail -3 || fail "cargo build --bin t004_theme"

echo "==> cargo test --bin t004_theme -- --nocapture"
cargo test --bin t004_theme -- --nocapture 2>&1 | tail -30 || fail "cargo test --bin t004_theme"

echo "==> ./target/debug/t004_theme --snap /tmp/t004-theme.png --size 1200x760"
./target/debug/t004_theme --snap /tmp/t004-theme.png --size 1200x760 > /tmp/t004-snap.log 2>&1 || { tail -20 /tmp/t004-snap.log; fail "--snap /tmp/t004-theme.png"; }

echo "==> ./target/debug/t004_theme --tree /tmp/t004-theme-tree.json --size 1200x760"
./target/debug/t004_theme --tree /tmp/t004-theme-tree.json --size 1200x760 > /tmp/t004-tree.log 2>&1 || { tail -20 /tmp/t004-tree.log; fail "--tree /tmp/t004-theme-tree.json"; }

echo "==> verify swatch fills against src/styles/tokens.css"
python3 - <<'PY' || fail "token comparison"
import json
import re
import struct

CSS = "../../src/styles/tokens.css"
TREE = "/tmp/t004-theme-tree.json"
PNG = "/tmp/t004-theme.png"

with open(CSS, encoding="utf-8") as f:
    raw = f.read()

# Strip /* ... */ comments first: the header comment mentions ":root".
stripped = re.sub(r"/\*.*?\*/", "", raw, flags=re.S)
start = stripped.find(":root {")
assert start >= 0, "no bare :root { block in tokens.css"
block = stripped[start + len(":root {"):]
block = block[:block.find("}")]

css = {}
for name, value in re.findall(r"--([a-z0-9-]+)\s*:\s*(#[0-9a-fA-F]{3,8})\s*;", block):
    v = value.lower()
    if len(v) == 4:  # #rgb -> #rrggbbff
        v = "#" + "".join(ch * 2 for ch in v[1:]) + "ff"
    elif len(v) == 7:  # #rrggbb -> #rrggbbff
        v = v + "ff"
    assert len(v) == 9, f"odd hex length for --{name}: {value}"
    css[name] = v
print(f"css direct hex declarations: {len(css)}")

with open(TREE, encoding="utf-8") as f:
    tree = json.load(f)

els = tree["elements"]
warnings = tree.get("warnings")
title = tree.get("title")
viewport = tree.get("viewport")
print("title:", repr(title))
print("viewport:", viewport)
print("warnings:", warnings)

mismatch = 0
n_ok = 0
for e in els:
    key = e.get("key") or ""
    if not key.startswith("swatch-"):
        continue
    cssname = key[len("swatch-"):]
    got = (e.get("fill") or "").lower()
    want = css.get(cssname)
    if want is None:
        print(f"MISSING IN CSS swatch-{cssname} got {got}")
        mismatch += 1
    elif got == want:
        print(f"OK swatch-{cssname} {got}")
        n_ok += 1
    else:
        print(f"MISMATCH {cssname} want {want} got {got}")
        mismatch += 1

if warnings != []:
    print(f"FAIL: warnings must be [], got {warnings!r}")
    raise SystemExit(1)
if title != "GitRune":
    print(f"FAIL: title must be 'GitRune', got {title!r}")
    raise SystemExit(1)

# Screenshot dimension sanity (default scale 2 -> 2400x1520 for a 1200x760 viewport).
with open(PNG, "rb") as f:
    head = f.read(24)
assert head[:8] == b"\x89PNG\r\n\x1a\n", f"{PNG} is not a PNG"
pw, ph = struct.unpack(">II", head[16:24])
print(f"snapshot: {PNG} {pw}x{ph}px (viewport {viewport[0]:.0f}x{viewport[1]:.0f}pt)")

print(f"checked={n_ok} mismatch={mismatch}")
if n_ok < 24 or mismatch != 0:
    print(f"FAIL: need n_ok >= 24 and mismatch == 0, got n_ok={n_ok} mismatch={mismatch}")
    raise SystemExit(1)
print(f"T004 TOKENS MATCH {n_ok} swatches")
PY

echo "T-004 acceptance: PASS"
exit 0
