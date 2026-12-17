#!/usr/bin/env bash
# T-106 acceptance: the diff view -- lib tests, then the real binary: --script taps a change row,
# the centre pane turns into the kit DiffView with added/removed rows coloured from
# --diff-inserted / --diff-deleted, and a second tap on another change switches files.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t106.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -36
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t106"; mkdir -p "$REPO"
printf 'one\ntwo\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
printf 'one\nTWO-EDITED\n' > "$REPO/a.txt"      # one line removed, one added
printf 'brand new\n' > "$REPO/new.txt"          # untracked
./target/debug/gitrune-desktop --open "$REPO" --snap /tmp/t106-diff.png --size 1200x800 >/dev/null 2>&1 || { echo "snap failed"; exit 1; }
cat > "$TMP/script.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "change-0"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script.json" --tree /tmp/t106-diff-tree.json --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -2 "$TMP/run.log"
python3 - <<'PY' || exit 1
import json
d = json.load(open('/tmp/t106-diff-tree.json'))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
els = d['elements']
by = {}
for e in els:
    if e.get('key'): by.setdefault(e['key'], []).append(e)
for k in ('diff-pane', 'diff-view', 'diff-title'):
    assert k in by, f'missing {k}; keys={sorted(by)}'
assert by['diff-title'][0].get('text') == 'a.txt', by['diff-title'][0].get('text')
assert 'code-editor' not in by, 'the editor must be replaced by the diff'
rows = [e for e in els if e.get('role') == 'listitem']
labels = [e.get('label') or '' for e in rows]
print('diff row labels:', labels)
assert any(l.startswith('added line') for l in labels), f'no added row: {labels}'
assert any(l.startswith('removed line') for l in labels), f'no removed row: {labels}'
assert any(l.startswith('unchanged line') for l in labels), f'no context row: {labels}'
added = [e for e in rows if (e.get('label') or '').startswith('added line')]
removed = [e for e in rows if (e.get('label') or '').startswith('removed line')]
ctx = [e for e in rows if (e.get('label') or '').startswith('unchanged line')]
print('fills: added', added[0].get('fill'), 'removed', removed[0].get('fill'), 'context', ctx[0].get('fill'))
assert added[0].get('fill') != removed[0].get('fill'), 'added and removed rows must differ in colour'
assert added[0].get('fill') != ctx[0].get('fill'), 'added rows must be tinted'
assert removed[0].get('fill') != ctx[0].get('fill'), 'removed rows must be tinted'
bars = [e for e in els if e.get('key') == 'bar' and e.get('fill')]
print('bar fills:', sorted({b['fill'] for b in bars}))
print('T106 diff view: PASS')
PY
cat > "$TMP/script2.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "change-1"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script2.json" --tree /tmp/t106-diff-tree2.json --size 1200x800 > "$TMP/run2.log" 2>&1; echo "second run exit=$?"
python3 - <<'PY' || exit 1
import json
d = json.load(open('/tmp/t106-diff-tree2.json'))
by = {e['key']: e for e in d['elements'] if e.get('key')}
assert by['diff-title'].get('text') == 'new.txt', by['diff-title'].get('text')
labels = [e.get('label') or '' for e in d['elements'] if e.get('role') == 'listitem']
print('untracked diff labels:', labels)
assert any(l.startswith('added line 1') for l in labels), labels
print('T106 untracked diff: PASS')
PY
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions"
    for s in t102-welcome t103-workbench t104-tree t105-changes t107-editor t108-save; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T106 acceptance: PASS"
