#!/usr/bin/env bash
# T-105 acceptance: the Git tab lists working-tree changes from ide-vcs status -- lib tests,
# then the real binary on a repo with one modified + one untracked file: tree shows both rows
# with their letters and colours, and --script tap change-1 selects it.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t105.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -34
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t105"; mkdir -p "$REPO"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
printf 'one\ntwo\n' > "$REPO/a.txt"
printf 'hello\n' > "$REPO/new.txt"
./target/debug/gitrune-desktop --open "$REPO" --snap /tmp/t105-changes.png --size 1200x800 >/dev/null 2>&1 || { echo "snap failed"; exit 1; }
./target/debug/gitrune-desktop --open "$REPO" --tree /tmp/t105-changes-tree.json --size 1200x800 >/dev/null 2>&1 || { echo "tree failed"; exit 1; }
file /tmp/t105-changes.png
python3 - <<'PY' || exit 1
import json
d = json.load(open('/tmp/t105-changes-tree.json'))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
els = d['elements']
by = {}
for e in els:
    if e.get('key'): by.setdefault(e['key'], []).append(e)
for k in ('changes-list', 'change-0', 'change-1', 'change-0-path', 'change-1-path'):
    assert k in by, f'missing {k}; keys={sorted(by)}'
assert 'changes-empty' not in by
assert by['change-0-path'][0]['text'] == 'a.txt' and by['change-1-path'][0]['text'] == 'new.txt'
m = by['change-0-unstaged'][0]; u = by['change-1-unstaged'][0]
print('change-0 letter:', m.get('text'), 'color:', m.get('color'), '| change-1 letter:', u.get('text'), 'color:', u.get('color'))
assert m.get('text') == 'M' and u.get('text') == 'U', (m, u)
assert m.get('color') != u.get('color'), 'M and U must be different colours'
bottom = by['pane-bottom'][0]['rect']
for i in (0, 1):
    r = by[f'change-{i}'][0]['rect']
    assert bottom[1] - 0.5 <= r[1] < bottom[1] + bottom[3], f'change-{i} {r} outside pane-bottom {bottom}'
print('T105 changes list: PASS')
PY
cat > "$TMP/script.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "change-1"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script.json" --tree /tmp/t105-after.json --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -2 "$TMP/run.log"
python3 - <<'PY' || exit 1
import json
d = json.load(open('/tmp/t105-after.json'))
by = {e['key']: e for e in d['elements'] if e.get('key')}
f0 = by['change-0'].get('fill'); f1 = by['change-1'].get('fill')
print('fills after tap: change-0', f0, 'change-1', f1)
assert f1 != f0, f'selected row must be highlighted: {f0} vs {f1}'
print('T105 click-selects-row: PASS')
PY
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions"
    for s in t102-welcome t103-workbench t104-tree t107-editor t108-save; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T105 acceptance: PASS"
