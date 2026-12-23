#!/usr/bin/env bash
# T-009 acceptance: build gitrune-desktop, check the headless baseline (--snap / --tree), then
# launch it with NO arguments and prove a real on-screen window appears.
# Evidence levels (docs/v3-mission.md §5.3):
#   T1 = cargo build exit 0, process stays alive, exits when killed, no leftovers
#   T2 = independent UI evidence: CoreGraphics on-screen window list (owner / title / bounds /
#        windowNumber) + a window-only screenshot via `screencapture -l <windowNumber>` when the
#        OS allows it (never a full-screen capture).
#
# Locked-screen note: while the macOS session is locked, `CGWindowListCopyWindowInfo` lists every
# app's window as a small Stage Manager thumbnail at negative X (a plain AppKit 1200x800 control
# window behaves identically). Only in that case (CGSSessionScreenIsLocked=1) does this script
# also ask WindowServer for the window's real frame (SLSGetWindowBounds) and prints both numbers
# with an explicit NOTE. On an unlocked screen the CoreGraphics bounds themselves must be
# >= 600x400 or the script fails.
set -uo pipefail

cd "$(dirname "$0")/.."

BIN=./target/debug/gitrune-desktop
RECENTS="$(mktemp -d /tmp/t009-recents.XXXXXX)"
export GITRUNE_RECENTS_DIR="$RECENTS"
PID=""

cleanup() {
    if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
        kill "$PID" 2>/dev/null || true
        wait "$PID" 2>/dev/null || true
    fi
    rm -rf "$RECENTS" 2>/dev/null || true
}
trap cleanup EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

echo "== 1. cargo build --bin gitrune-desktop =="
cargo build --bin gitrune-desktop 2>&1 | tee /tmp/t009-build.log | tail -3
[ "${PIPESTATUS[0]}" -eq 0 ] || { cat /tmp/t009-build.log; fail "cargo build --bin gitrune-desktop failed"; }
if grep -q '^warning' /tmp/t009-build.log; then
    echo "WARNING: cargo printed warnings (see above)"
fi

echo
echo "== 2a. headless --snap baseline =="
"$BIN" --snap /tmp/t009-window.png --size 1200x800 > /tmp/t009-snap.log 2>&1
[ $? -eq 0 ] || { cat /tmp/t009-snap.log; fail "--snap failed"; }
tail -1 /tmp/t009-snap.log
file /tmp/t009-window.png
sips -g pixelWidth -g pixelHeight /tmp/t009-window.png
SNAP_DIMS=$(sips -g pixelWidth -g pixelHeight /tmp/t009-window.png | awk '/pixelWidth:/{w=$2} /pixelHeight:/{h=$2} END{print w "x" h}')
[ "$SNAP_DIMS" = "2400x1600" ] || fail "--snap is $SNAP_DIMS, expected 2400x1600 (1200x800 @2x)"
echo "snap OK: $SNAP_DIMS (1200x800 @2x)"

echo
echo "== 2b. headless --tree baseline =="
"$BIN" --tree /tmp/t009-tree.json --size 1200x800 > /tmp/t009-tree.log 2>&1
[ $? -eq 0 ] || { cat /tmp/t009-tree.log; fail "--tree failed"; }
python3 - <<'PY'
import json

d = json.load(open("/tmp/t009-tree.json"))
assert d["title"] == "GitRune", f"title={d['title']!r}"
assert d["viewport"] == [1200.0, 800.0], f"viewport={d['viewport']!r}"
assert d["warnings"] == [], f"warnings={d['warnings']!r}"
hits = [e for e in d["elements"] if e.get("text") == "GitRune"]
assert hits, "no element with text == 'GitRune'"
print(f"tree OK: title={d['title']!r} viewport={d['viewport']} warnings={d['warnings']}")
print(f"  elements={len(d['elements'])} root fill={d['elements'][0].get('fill')} (tok::theme(true).bg)")
for e in hits:
    print(f"  text element: role={e.get('role')} text={e.get('text')!r} rect={e.get('rect')} color={e.get('color')}")
PY
[ $? -eq 0 ] || fail "--tree assertions failed"

echo
echo "== 3. launch with no arguments =="
"$BIN" > /tmp/t009-run.log 2>&1 &
PID=$!
sleep 7
if ! kill -0 "$PID" 2>/dev/null; then
    echo "--- /tmp/t009-run.log ---"
    cat /tmp/t009-run.log
    fail "GUI process $PID was not alive after 7s"
fi
echo "process $PID alive after 7s (launched with no arguments)"
echo "--- /tmp/t009-run.log ---"
cat /tmp/t009-run.log
echo "--- end of /tmp/t009-run.log ---"
if grep -qiE 'panic|error' /tmp/t009-run.log; then
    fail "panic/error found in /tmp/t009-run.log"
fi

echo
echo "== 4. independent T2 evidence: CoreGraphics on-screen window list =="
cat > /tmp/t009-winlist.swift <<'SWIFT'
import CoreGraphics
import Foundation

if let d = CGSessionCopyCurrentDictionary() as? [String: Any] {
    let raw = d["CGSSessionScreenIsLocked"]
    let locked: Bool
    if let b = raw as? Bool {
        locked = b
    } else if let n = raw as? NSNumber {
        locked = n.boolValue
    } else {
        locked = false
    }
    print("#SESSION\tlocked=\(locked ? 1 : 0)")
} else {
    print("#SESSION\tlocked=0")
}

let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for w in list {
    let owner = w[kCGWindowOwnerName as String] as? String ?? ""
    let pid = w[kCGWindowOwnerPID as String] as? Int ?? -1
    let num = w[kCGWindowNumber as String] as? Int ?? -1
    let layer = w[kCGWindowLayer as String] as? Int ?? -1
    let name = w[kCGWindowName as String] as? String ?? ""
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let x = b["X"] as? Double ?? 0.0
    let y = b["Y"] as? Double ?? 0.0
    let wd = b["Width"] as? Double ?? 0.0
    let ht = b["Height"] as? Double ?? 0.0
    print("\(owner)\t\(pid)\t\(num)\t\(layer)\t\(x)\t\(y)\t\(wd)\t\(ht)\t\(name)")
}
SWIFT
swift /tmp/t009-winlist.swift > /tmp/t009-winlist.tsv 2> /tmp/t009-swift.err
SWIFT_RC=$?
if [ "$SWIFT_RC" -ne 0 ]; then
    cat /tmp/t009-swift.err
    fail "swift CoreGraphics window query failed (exit $SWIFT_RC)"
fi
python3 - "$PID" <<'PY'
import ctypes
import sys

pid = int(sys.argv[1])
sess = "locked=0"
rows = []
for line in open("/tmp/t009-winlist.tsv"):
    line = line.rstrip("\n")
    if not line:
        continue
    if line.startswith("#SESSION\t"):
        sess = line.split("\t", 1)[1]
        continue
    owner, wpid, num, layer, x, y, w, h, name = line.split("\t", 8)
    rows.append(dict(owner=owner, pid=int(wpid), num=int(num), layer=int(layer),
                     x=float(x), y=float(y), w=float(w), h=float(h), name=name))

print(f"CGWindowListCopyWindowInfo([.optionOnScreenOnly]): {len(rows)} on-screen windows; session {sess}")
print(f"-- rows related to pid {pid} / owner or title containing GitRune --")
for r in rows:
    if r["pid"] == pid or "gitrune" in r["owner"].lower() or r["name"] == "GitRune":
        tag = "OURS" if r["pid"] == pid else "other"
        print(f"  [{tag}] owner={r['owner']!r} pid={r['pid']} windowNumber={r['num']} layer={r['layer']} "
              f"name={r['name']!r} bounds=(x={r['x']:g}, y={r['y']:g}, w={r['w']:g}, h={r['h']:g})")

mine = [r for r in rows if r["pid"] == pid and r["name"] == "GitRune" and r["layer"] == 0]
if not mine:
    print(f"FAIL: no on-screen layer-0 window of pid {pid} titled 'GitRune'")
    sys.exit(1)
win = max(mine, key=lambda r: r["w"] * r["h"])
print(f"OURS: windowNumber={win['num']} owner={win['owner']!r} name={win['name']!r} "
      f"CGWindowBounds: w={win['w']:g} h={win['h']:g} at ({win['x']:g},{win['y']:g})")
open("/tmp/t009-wn.txt", "w").write(str(win["num"]))

if win["w"] >= 600 and win["h"] >= 400:
    print(f"ASSERT PASS (CoreGraphics bounds): visible window {win['num']} name={win['name']!r} "
          f"is {win['w']:g}x{win['h']:g} (>= 600x400)")
    sys.exit(0)

# CG bounds are below 600x400. Only a locked session may explain this (Stage Manager thumbnail).
if sess != "locked=1":
    print(f"FAIL: CoreGraphics bounds {win['w']:g}x{win['h']:g} are below 600x400 on an unlocked session")
    sys.exit(1)

sl = ctypes.CDLL("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight")

class CGPoint(ctypes.Structure):
    _fields_ = [("x", ctypes.c_double), ("y", ctypes.c_double)]

class CGSize(ctypes.Structure):
    _fields_ = [("width", ctypes.c_double), ("height", ctypes.c_double)]

class CGRect(ctypes.Structure):
    _fields_ = [("origin", CGPoint), ("size", CGSize)]

sl.SLSMainConnectionID.restype = ctypes.c_int32
sl.SLSGetWindowBounds.argtypes = [ctypes.c_int32, ctypes.c_uint32, ctypes.POINTER(CGRect)]
sl.SLSGetWindowBounds.restype = ctypes.c_int32
cid = sl.SLSMainConnectionID()
rect = CGRect()
rc = sl.SLSGetWindowBounds(cid, win["num"], ctypes.byref(rect))
print("NOTE: the screen is locked (CGSSessionScreenIsLocked=1): with Stage Manager on, a locked "
      f"session makes CoreGraphics list window {win['num']} as a {win['w']:g}x{win['h']:g} thumbnail. "
      "A plain AppKit 1200x800 control window is listed the same way.")
print(f"WindowServer SLSGetWindowBounds(window {win['num']}): rc={rc} "
      f"origin=({rect.origin.x:g},{rect.origin.y:g}) size={rect.size.width:g}x{rect.size.height:g}")
if rc == 0 and rect.size.width >= 600 and rect.size.height >= 400 and win["name"] == "GitRune":
    print(f"ASSERT PASS (WindowServer frame, screen locked): window {win['num']} name={win['name']!r} "
          f"is {rect.size.width:g}x{rect.size.height:g} (>= 600x400)")
    sys.exit(0)
print("FAIL: real window frame is below 600x400")
sys.exit(1)
PY
[ $? -eq 0 ] || fail "window assertion failed"
WN=$(cat /tmp/t009-wn.txt 2>/dev/null || true)

echo
echo "== 5. window-only screenshot (screencapture -l $WN; never the whole screen) =="
if [ -n "$WN" ]; then
    rm -f /tmp/t009-window-live.png
    screencapture -l "$WN" /tmp/t009-window-live.png 2> /tmp/t009-screencapture.err
    SC_RC=$?
    if [ "$SC_RC" -eq 0 ] && [ -s /tmp/t009-window-live.png ]; then
        file /tmp/t009-window-live.png
        sips -g pixelWidth -g pixelHeight /tmp/t009-window-live.png
        echo "live screenshot OK: /tmp/t009-window-live.png"
    else
        echo "live screenshot NOT captured (screencapture -l $WN exit $SC_RC: $(cat /tmp/t009-screencapture.err 2>/dev/null))"
        echo "NOTE: recording the miss only; it does not change this script's exit code"
    fi
else
    echo "live screenshot skipped: no windowNumber"
fi

echo
echo "== 6. shutdown =="
kill "$PID" 2>/dev/null
wait "$PID" 2>/dev/null
WAIT_RC=$?
if kill -0 "$PID" 2>/dev/null; then
    fail "process $PID still alive after kill"
fi
echo "process $PID exited (kill/wait status $WAIT_RC ignored: SIGTERM)"
PID=""
LEFT=$(pgrep -f 'target/debug/gitrune-desktop' || true)
if [ -n "$LEFT" ]; then
    echo "pgrep -f 'target/debug/gitrune-desktop' still lists:"
    echo "$LEFT"
    fail "leftover gitrune-desktop process(es)"
fi
echo "pgrep -f 'target/debug/gitrune-desktop': no leftover process"

echo
echo "T-009 PASS"
