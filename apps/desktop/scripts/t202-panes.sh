#!/usr/bin/env bash
# T-202 acceptance: tool panes can be toggled/collapsed from the View menu -- lib tests, then
# the real binary: --script menu View/ToggleBottomPanel -> pane-bottom leaves the tree and the
# centre grows; View/ToggleSidebar -> centre full width; View/ZoomIn -> viewport shrinks;
# plus regressions (one level deep, guarded).
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t202.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -20
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t202"; mkdir -p "$REPO/src"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
printf 'one\ntwo\n' > "$REPO/a.txt"
run() { # run <out-tree> <menu-id>
  printf '[{"t": 0.30, "menu": "%s"}]\n' "$2" > "$TMP/s.json"
  ./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/s.json" --tree "$1" --size 1200x800 > "$TMP/run.log" 2>&1
  echo "menu $2 -> exit=$?"
}
./target/debug/gitrune-desktop --open "$REPO" --tree "$TMP/base.json" --size 1200x800 >/dev/null 2>&1 || { echo "base tree failed"; exit 1; }
run "$TMP/nobottom.json" "View/ToggleBottomPanel"
run "$TMP/noside.json" "View/ToggleSidebar"
run "$TMP/zoomin.json" "View/ZoomIn"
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
base = bykey(load('base.json'))
assert 'pane-bottom' in base and 'pane-center' in base and 'pane-left' in base
c0 = base['pane-center'][0]['rect']; b0 = base['pane-bottom'][0]['rect']; l0 = base['pane-left'][0]['rect']
print('base: pane-left', l0, 'pane-center', c0, 'pane-bottom', b0)
nb = load('nobottom.json'); nk = bykey(nb)
assert 'pane-bottom' not in nk, f"View/ToggleBottomPanel must remove pane-bottom: {sorted(nk)}"
assert 'split-center-bottom' not in nk, 'the split container must be gone when collapsed'
c1 = nk['pane-center'][0]['rect']
print('after ToggleBottomPanel: pane-center', c1, '| warnings', nb['warnings'])
assert c1[3] > c0[3] + 100.0, f'centre must grow: {c0} -> {c1}'
assert nb['warnings'] == [], nb['warnings']
ns = load('noside.json'); sk = bykey(ns)
c2 = sk['pane-center'][0]['rect']; l2 = (sk.get('pane-left') or [{}])[0]
print('after ToggleSidebar: pane-center', c2, '| pane-left', l2.get('rect'), 'opacity', l2.get('opacity'), '| warnings', ns['warnings'])
assert c2[0] < 0.5 and c2[2] > c0[2] + 100.0, f'sidebar collapse must widen the centre to x=0: {c2}'
zi = load('zoomin.json'); zk = bykey(zi)
r = zk['workbench-root'][0]['rect']; vp = zi['viewport']
print('after ZoomIn: viewport', vp, 'workbench-root', r, '| warnings', zi['warnings'])
assert vp[0] < 1200.0 - 1.0 and r[2] < 1200.0 - 1.0, f'ZoomIn must shrink the layout: viewport {vp} root {r}'
assert zi['warnings'] == [], zi['warnings']
print('T202 panes acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T202 acceptance: PASS"
