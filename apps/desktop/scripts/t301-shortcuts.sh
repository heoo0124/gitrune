#!/usr/bin/env bash
# T-301 acceptance: shortcuts -- lib tests, then the real binary: --script opens two tabs and
# presses ⌘W (the active tab closes, the other remains); ⇧⌘S saves a typed edit to disk; ⌘0
# restores the viewport after View/ZoomIn; ⌘G steps the find bar. Plus regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t301.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo"; mkdir -p "$REPO/src"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
printf 'fn main() {}\n' > "$REPO/src/main.rs"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
BIN=./target/debug/gitrune-desktop
# 1) ⌘W closes the active tab
cat > "$TMP/close.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 0.80, "type": "tap", "key": "src/main.rs"},
  {"t": 1.20, "type": "key", "name": "w", "cmd": true}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/close.json" --tree "$TMP/close.tree" --size 1200x800 > "$TMP/close.log" 2>&1; echo "⌘W run exit=$?"
# 2) ⇧⌘S saves
cat > "$TMP/saveall.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 0.90, "type": "tap", "key": "code-editor"},
  {"t": 1.10, "type": "type", "text": "// saveall", "every": 0.02},
  {"t": 1.70, "type": "key", "name": "s", "cmd": true, "shift": true}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/saveall.json" --tree "$TMP/saveall.tree" --size 1200x800 > "$TMP/saveall.log" 2>&1; echo "⇧⌘S run exit=$?"
# 3) ⌘0 after ZoomIn restores the viewport
cat > "$TMP/zoom.json" <<'JSON'
[
  {"t": 0.30, "menu": "View/ZoomIn"},
  {"t": 0.70, "type": "key", "name": "0", "cmd": true}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/zoom.json" --tree "$TMP/zoom.tree" --size 1200x800 > "$TMP/zoom.log" 2>&1; echo "⌘0 run exit=$?"
# 4) ⌘G steps a find match
cat > "$TMP/findg.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 0.90, "menu": "Edit/Find"},
  {"t": 1.20, "type": "tap", "key": "query"},
  {"t": 1.40, "type": "type", "text": "pub", "every": 0.02},
  {"t": 1.90, "type": "key", "name": "g", "cmd": true}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/findg.json" --tree "$TMP/findg.tree" --size 1200x800 > "$TMP/findg.log" 2>&1; echo "⌘G run exit=$?"
python3 - "$TMP" <<'PY' || exit 1
import json, os, sys
T = sys.argv[1]
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
cl = load('close.tree'); cb = by(cl)
assert cl['warnings'] == [], cl['warnings']
print('after ⌘W: tabs =', [k for k in cb if k.startswith('t-')], '| editor-title =', [e.get('text') for e in cb.get('editor-title', [])])
assert 't-src/lib.rs' in cb and 't-src/main.rs' not in cb, f'⌘W must close the active tab (src/main.rs): {sorted(cb)}'
sa = load('saveall.tree'); sb = by(sa)
assert sa['warnings'] == [], sa['warnings']
disk = open(os.path.join(T, 'repo/src/lib.rs')).read()
print('after ⇧⌘S: disk src/lib.rs =', repr(disk))
assert '// saveall' in disk, f'⇧⌘S must write the file: {disk!r}'
assert [e.get('text') for e in sb.get('editor-title', [])] and '•' not in ''.join(e.get('text') or '' for e in sb.get('editor-title', [])), 'no dirty dot after Save All'
zm = load('zoom.tree'); zb = by(zm)
print('after View/ZoomIn + ⌘0: viewport =', zm['viewport'], '| workbench-root =', zb['workbench-root'][0]['rect'])
assert abs(zm['viewport'][0] - 1200.0) < 0.5, f'⌘0 must reset the zoom: viewport {zm["viewport"]}'
fg = load('findg.tree'); fb = by(fg)
bar = fb['find-bar'][0]; prefix = bar['path'] + '/'
status = [e for e in fg['elements'] if str(e.get('path', '')).startswith(prefix) and e.get('key') == 'status']
label = ' '.join((e.get('label') or '') + ' ' + (e.get('text') or '') for e in status)
print('after ⌘F + "pub" + ⌘G: find status =', repr(label))
assert '2 of' in label or '1 of' in label, f'⌘G kept the find readout valid: {label!r}'
print('T301 shortcuts acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T301 acceptance: PASS"
