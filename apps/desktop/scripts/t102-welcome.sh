#!/usr/bin/env bash
# T-102 acceptance: application skeleton + welcome page (M1 steps 1 and 2).
#
# Builds the library and the `gitrune-desktop` binary, runs the library unit tests, then drives
# the real binary headlessly with `--snap` / `--tree` against a throwaway recents directory:
#   * two temporary git repositories are opened at launch through the app's own `--open <path>`
#     argument (Rune leaves unknown arguments to the app via `rune::extra_args`), which writes
#     `<recents>/recent.json` exactly like a user opening them from the welcome page;
#   * a launch with no app arguments renders the welcome page: `welcome-root`, `welcome-title`
#     ("GitRune"), one clickable `recent-<i>` per project, newest first, no `welcome-empty`;
#   * a launch with `--open <repo-alpha>` renders the workbench placeholder: `workbench-root`
#     showing the opened path, and no `welcome-root`.
#
# The old Tauri app uses `dev.gitrune.app` and this rune app its own, separate
# `dev.gitrune.rune` data dir; nothing here touches either real one:
# every run points `GITRUNE_RECENTS_DIR` at a fresh temporary directory.
set -uo pipefail

cd "$(dirname "$0")/.."

BIN=./target/debug/gitrune-desktop
TMP=$(mktemp -d /tmp/t102.XXXXXX)
WELCOME_SNAP=/tmp/t102-welcome.png
WELCOME_TREE=/tmp/t102-welcome-tree.json
WORKBENCH_TREE=/tmp/t102-workbench-tree.json

cleanup() {
    rm -rf "$TMP"
}
trap cleanup EXIT

fail() {
    echo "t102-welcome: FAILED: $*" >&2
    exit 1
}

echo "==> cargo build --lib"
cargo build --lib 2>&1 | tail -2 || fail "cargo build --lib"

echo "==> cargo build --bin gitrune-desktop"
cargo build --bin gitrune-desktop 2>&1 | tail -2 || fail "cargo build --bin gitrune-desktop"

echo "==> cargo test --lib"
cargo test --lib 2>&1 | tail -20 || fail "cargo test --lib"

[ -x "$BIN" ] || fail "$BIN is missing or not executable"

echo
echo "==> temporary repositories + recents directory in $TMP"
git init -q -b main "$TMP/repo-alpha" || fail "git init repo-alpha"
(
    cd "$TMP/repo-alpha" || exit 1
    echo alpha > a.txt
    git -c user.name=T -c user.email=t@example.com add a.txt
    git -c user.name=T -c user.email=t@example.com commit -q -m "alpha initial"
) || fail "first commit in repo-alpha"
git init -q -b main "$TMP/repo-beta" || fail "git init repo-beta"
(
    cd "$TMP/repo-beta" || exit 1
    echo beta > b.txt
    git -c user.name=T -c user.email=t@example.com add b.txt
    git -c user.name=T -c user.email=t@example.com commit -q -m "beta initial"
) || fail "first commit in repo-beta"

export GITRUNE_RECENTS_DIR="$TMP/recents"
[ "$GITRUNE_RECENTS_DIR" = "$TMP/recents" ] || fail "GITRUNE_RECENTS_DIR was not exported"

echo
echo "==> open both projects at launch (--open <path>) so recent.json exists"
"$BIN" --open "$TMP/repo-alpha" --tree "$TMP/open-alpha-tree.json" --size 1200x800 > "$TMP/open-alpha.log" 2>&1 \
    || { tail -20 "$TMP/open-alpha.log"; fail "--open $TMP/repo-alpha"; }
"$BIN" --open "$TMP/repo-beta" --tree "$TMP/open-beta-tree.json" --size 1200x800 > "$TMP/open-beta.log" 2>&1 \
    || { tail -20 "$TMP/open-beta.log"; fail "--open $TMP/repo-beta"; }
[ -f "$TMP/recents/recent.json" ] || fail "$TMP/recents/recent.json was not written"
cat "$TMP/recents/recent.json"
echo

echo "==> welcome page: --snap $WELCOME_SNAP --size 1200x800"
"$BIN" --snap "$WELCOME_SNAP" --size 1200x800 > "$TMP/welcome-snap.log" 2>&1 \
    || { tail -20 "$TMP/welcome-snap.log"; fail "--snap $WELCOME_SNAP"; }
file "$WELCOME_SNAP"

echo "==> welcome page: --tree $WELCOME_TREE --size 1200x800"
"$BIN" --tree "$WELCOME_TREE" --size 1200x800 > "$TMP/welcome-tree.log" 2>&1 \
    || { tail -20 "$TMP/welcome-tree.log"; fail "--tree $WELCOME_TREE"; }

echo "==> workbench placeholder: --open repo-alpha --tree $WORKBENCH_TREE --size 1200x800"
"$BIN" --open "$TMP/repo-alpha" --tree "$WORKBENCH_TREE" --size 1200x800 > "$TMP/workbench-tree.log" 2>&1 \
    || { tail -20 "$TMP/workbench-tree.log"; fail "--open $TMP/repo-alpha --tree $WORKBENCH_TREE"; }

echo
echo "==> assertions"
T102_TMP="$TMP" python3 - "$WELCOME_TREE" "$WORKBENCH_TREE" "$WELCOME_SNAP" <<'PY' || fail "tree assertions"
import json
import os
import struct
import sys

welcome_tree, workbench_tree, welcome_snap = sys.argv[1], sys.argv[2], sys.argv[3]
tmp = os.environ["T102_TMP"]
alpha = os.path.join(tmp, "repo-alpha")
beta = os.path.join(tmp, "repo-beta")


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def with_key(tree, key):
    return [e for e in tree["elements"] if e.get("key") == key]


def texts(tree):
    return [e.get("text") for e in tree["elements"] if e.get("text")]


def label_of(tree, key):
    hits = with_key(tree, key)
    assert hits, f"no element keyed {key!r}"
    e = hits[0]
    return e.get("label") or e.get("accessible_name") or e.get("text") or ""


# ---- welcome page (M1 steps 1 and 2) ----
w = load(welcome_tree)
assert w["title"] == "GitRune", f"title={w['title']!r}"
assert w["viewport"] == [1200.0, 800.0], f"viewport={w['viewport']!r}"
assert w["warnings"] == [], f"warnings={w['warnings']!r}"
assert with_key(w, "welcome-root"), "missing welcome-root"
assert with_key(w, "welcome-title"), "missing welcome-title"
assert with_key(w, "recent-0"), "missing recent-0"
assert with_key(w, "recent-1"), "missing recent-1"
assert not with_key(w, "welcome-empty"), "welcome-empty must not show while recents exist"

all_text = texts(w)
assert "GitRune" in all_text, f"'GitRune' missing from element texts: {all_text}"
assert any("repo-beta" in t for t in all_text), f"'repo-beta' missing from element texts: {all_text}"
assert any("repo-alpha" in t for t in all_text), f"'repo-alpha' missing from element texts: {all_text}"

# repo-beta was opened last, so it is recent-0; repo-alpha follows as recent-1.
assert "repo-beta" in label_of(w, "recent-0"), f"recent-0 shows {label_of(w, 'recent-0')!r}, expected repo-beta"
assert "repo-alpha" in label_of(w, "recent-1"), f"recent-1 shows {label_of(w, 'recent-1')!r}, expected repo-alpha"

print(f"welcome tree OK: title={w['title']!r} viewport={w['viewport']} warnings={w['warnings']}")
print(f"  elements={len(w['elements'])}")
for key in ("welcome-root", "welcome-title", "welcome-list", "recent-0", "recent-1"):
    hits = with_key(w, key)
    if hits:
        e = hits[0]
        text = e.get("text") or e.get("label") or ""
        print(f"  key={key!r} role={e.get('role')!r} text={text!r} rect={e.get('rect')}")

# ---- snapshot: a real PNG of the welcome page ----
with open(welcome_snap, "rb") as f:
    head = f.read(24)
assert head[:8] == b"\x89PNG\r\n\x1a\n", f"{welcome_snap} is not a PNG"
width, height = struct.unpack(">II", head[16:24])
assert (width, height) == (2400, 1600), f"{welcome_snap} is {width}x{height}, expected 2400x1600 (1200x800 @2x)"
print(f"snapshot OK: {welcome_snap} {width}x{height} (1200x800 @2x)")

# ---- workbench placeholder (route switch) ----
wb = load(workbench_tree)
assert wb["title"] == "GitRune", f"title={wb['title']!r}"
assert wb["viewport"] == [1200.0, 800.0], f"viewport={wb['viewport']!r}"
assert wb["warnings"] == [], f"warnings={wb['warnings']!r}"
assert with_key(wb, "workbench-root"), "missing workbench-root"
assert not with_key(wb, "welcome-root"), "welcome-root must be gone on the workbench route"
wb_text = texts(wb)
assert any(alpha in t for t in wb_text), f"workbench must show the opened path {alpha!r}: {wb_text}"
print(f"workbench tree OK: title={wb['title']!r} viewport={wb['viewport']} warnings={wb['warnings']}")
print(f"  elements={len(wb['elements'])} texts={wb_text}")
PY

echo
echo "T102 acceptance: PASS"
exit 0
