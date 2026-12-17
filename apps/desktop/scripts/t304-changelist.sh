#!/usr/bin/env bash
# T-304 acceptance: change lists -- lib tests (chips, new list, move, filter, persistence +
# reopen reload, defaults), then the real binary: two untracked files → Git tab shows
# changelist-bar + cl-chip-all/cl-chip-default/cl-new/cl-move; --script taps cl-new then All
# then change-0 then cl-move → status "Moved …" and "<repo>/.gitrune/changelists.json" exists
# with the moved file under cl-2. Plus guarded one-level-deep regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t304.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo"; mkdir -p "$REPO/src"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
printf 'b\n' > "$REPO/b.txt"; printf 'c\n' > "$REPO/c.txt"
BIN=./target/debug/gitrune-desktop
# 1) plain run: the Git tab shows the changelist bar and the default chip
"$BIN" --open "$REPO" --tree "$TMP/base.tree" --size 1200x800 > "$TMP/base.log" 2>&1; echo "base exit=$?"
# 2) scripted: New changelist → All → select change-0 → Move here
cat > "$TMP/flow.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "cl-new"},
  {"t": 0.80, "type": "tap", "key": "cl-chip-all"},
  {"t": 1.20, "type": "tap", "key": "change-0"},
  {"t": 1.80, "type": "tap", "key": "cl-move"}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/flow.json" --tree "$TMP/flow.tree" --size 1200x800 > "$TMP/flow.log" 2>&1; echo "changelist flow exit=$?"
python3 - "$TMP" "$REPO" <<'PY' || exit 1
import json, os, sys
T, repo = sys.argv[1], sys.argv[2]
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
base = load('base.tree'); bb = by(base)
assert base['warnings'] == [], base['warnings']
for k in ('changelist-bar', 'cl-chip-all', 'cl-chip-default', 'cl-new', 'cl-move'):
    assert k in bb, f'missing {k}; keys={sorted(k for k in bb if k.startswith("cl-") or k.startswith("change"))}'
print('base: changelist bar present; change rows:', sorted(k for k in bb if k.startswith('change-') and k.count('-') == 1))
flow = load('flow.tree'); fb = by(flow)
assert flow['warnings'] == [], flow['warnings']
status = ' '.join((e.get('text') or '') for e in fb.get('workbench-status', []))
print('flow status:', repr(status))
moved = status.strip().removeprefix('Moved ').split(' to ')[0] if status.startswith('Moved ') else ''
assert status.startswith('Moved ') and status.endswith('Changelist 2'), f'cl-move status: {status!r}'
cj = os.path.join(repo, '.gitrune', 'changelists.json')
assert os.path.isfile(cj), f'persisted: {cj}'
state = json.load(open(cj))
print('changelists.json: lists=', [(l['id'], l['name']) for l in state['lists']], 'active=', state['active'], 'files=', state['files'])
assert len(state['lists']) == 2, state['lists']
assert state['active'] == 'cl-2', state['active']
assert state['files'].get(moved) == 'cl-2', f'{moved!r} must be recorded under cl-2: {state["files"]}'
assert 'cl-chip-cl-2' in fb, 'the new chip is rendered'
print('T304 changelist acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration t302-blame t303-stash; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T304 acceptance: PASS"
