#!/usr/bin/env bash
# T-201 acceptance: the native menu bar wired into the real app -- lib tests (menu tree + every
# action), then the real binary driven by --script {"menu": ...}: Toggle Sidebar collapses the
# left pane, Zoom In shrinks the layout, Git/Commit selects the Commit tab; plus regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t201.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -20
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t201"; mkdir -p "$REPO/src"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
printf 'one\ntwo\n' > "$REPO/a.txt"
run() { # run <tree-out> <menu-id>
  printf '[{"t": 0.30, "menu": "%s"}]\n' "$2" > "$TMP/s.json"
  ./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/s.json" --tree "$1" --size 1200x800 > "$TMP/run.log" 2>&1
  echo "menu $2 -> exit=$? tree=$1"
}
./target/debug/gitrune-desktop --open "$REPO" --tree "$TMP/base.json" --size 1200x800 >/dev/null 2>&1 || { echo "base tree failed"; exit 1; }
run "$TMP/sidebar.json" "View/ToggleSidebar"
run "$TMP/zoomin.json" "View/ZoomIn"
run "$TMP/commit.json" "Git/Commit"
run "$TMP/log.json" "Tools/GitLog"
python3 - "$TMP" <<'PY' || exit 1
import json, sys, os
T = sys.argv[1]
def load(n): return json.load(open(os.path.join(T, n)))
def bykey(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
base = load('base.json'); bb = bykey(base)
assert 'pane-left' in bb, 'base tree lacks pane-left'
lw0 = bb['pane-left'][0]['rect'][2]
print('base: pane-left width', lw0, '| keys w/ pane-left:', 'pane-left' in bb)
sb = load('sidebar.json'); sbk = bykey(sb)
lw1 = sbk['pane-left'][0]['rect'][2] if 'pane-left' in sbk else None
lo1 = sbk['pane-left'][0].get('opacity') if 'pane-left' in sbk else None
cx1 = sbk.get('pane-center', [{}])[0].get('rect')
print('after View/ToggleSidebar: pane-left width', lw1, '| pane-left opacity', lo1, '| pane-center rect', cx1, '| present:', 'pane-left' in sbk, '| elements', len(sb['elements']), '| warnings', sb['warnings'])
# Measured: SplitView animates the closed sidebar to opacity 0 (rect width stays 240) and the
# centre pane expands over the full 1200pt; pane-open/sidebar-grip controls disappear.
collapsed_by_rect = (lw1 is None) or (lw1 < lw0 - 50)
collapsed_by_fade = lo1 is not None and lo1 < 0.05 and cx1 is not None and cx1[0] < 0.5 and cx1[2] > 1200.0 - 50.0
assert collapsed_by_rect or collapsed_by_fade, f'Toggle Sidebar must collapse pane-left: base {lw0} -> {lw1} opacity {lo1} center {cx1} (or absent)'
zi = load('zoomin.json'); zb = bykey(zi)
z1 = zb.get('pane-left', zb.get('workbench-root', [{}])[0:1])[0] if ('pane-left' in zb or 'workbench-root' in zb) else None
print('after View/ZoomIn: workbench-root rect', zb.get('workbench-root', [{}])[0].get('rect'), '| pane-left rect', (zb.get('pane-left') or [{}])[0].get('rect'), '| viewport', zi.get('viewport'))
wr = (zb.get('workbench-root') or [{}])[0].get('rect')
assert wr is not None and wr[2] < 1200.0 - 1.0, f'ZoomIn must shrink the layout: workbench-root {wr}'
cm = load('commit.json'); ck = bykey(cm)
print('after Git/Commit: commit-panel present:', 'commit-panel' in ck, '| changes-list present:', 'changes-list' in ck)
assert 'commit-panel' in ck, 'Git/Commit must select the Commit tab (commit-panel in tree)'
lg = load('log.json'); lk = bykey(lg)
print('after Tools/GitLog: log-panel present:', 'log-panel' in lk)
assert 'log-panel' in lk, 'Tools/GitLog must select the Log tab (log-panel in tree)'
print('T201 menu acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T201 acceptance: PASS"
