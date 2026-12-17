#!/usr/bin/env bash
# T-205 acceptance: editor find -- lib tests, then the real binary: --script taps src/lib.rs open,
# fires the {"menu": "Edit/Find"} action, taps the find bar's query input and types "main":
# the kit FindBar renders in the centre pane (find-bar + query/prev/next/close/status in the tree,
# status "1 of 1", prev/next enabled, code-editor inside pane-center); plus regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t205.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -20
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t205"; mkdir -p "$REPO/src"
printf 'fn main() {\n    let x = 42;\n    println!("{x}");\n}\n' > "$REPO/src/lib.rs"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
cat > "$TMP/s.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 1.00, "menu": "Edit/Find"},
  {"t": 1.20, "type": "tap", "key": "query"},
  {"t": 1.40, "type": "type", "text": "main", "every": 0.02}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/s.json" --tree "$TMP/find.json" --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -2 "$TMP/run.log" | cut -c1-200
python3 - "$TMP/find.json" <<'PY' || exit 1
import json, sys
d = json.load(open(sys.argv[1]))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
# NOTE: the editor tab pill (earlier in tree order) also carries keyed `status` and `close`
# elements, so the find bar's own parts are looked up *under* the find-bar path.
bars = [e for e in d['elements'] if e.get('key') == 'find-bar']
assert bars, f'missing find-bar; keys sample={sorted({e.get("key") for e in d["elements"] if e.get("key")})[:50]}'
bar = bars[0]
prefix = bar['path'] + '/'
under = {}
for e in d['elements']:
    p = str(e.get('path', ''))
    if p.startswith(prefix):
        under.setdefault(e.get('key'), []).append(e)
for k in ('query', 'prev', 'next', 'close', 'status'):
    assert k in under, f'missing find-bar/{k}; under find-bar: {sorted(k for k in under if k)}'
top = {}
for e in d['elements']:
    k = e.get('key')
    if k: top.setdefault(k, []).append(e)
for k in ('code-editor', 'editor-tabs', 'editor-title'):
    assert k in top, f'missing {k}'
status = under['status'][0]
query_input = under['query'][0]['path'] + '/value/input'
q = [e for e in d['elements'] if e.get('path') == query_input]
assert q and q[0].get('text') == 'main', f'typed query must reach the find input: {q[0].get("text") if q else None!r}'
print('find-bar rect:', bar.get('rect'), '| status label:', status.get('label'), '| prev disabled:', under['prev'][0].get('disabled'), '| next disabled:', under['next'][0].get('disabled'))
print('query input text:', repr(q[0].get('text')), 'focused:', q[0].get('focused'), '| code-editor rect:', top['code-editor'][0].get('rect'), '| pane-center rect:', top['pane-center'][0].get('rect'), '| editor-title:', [e.get('text') for e in top.get('editor-title', [])])
assert status.get('label') == '1 of 1', status.get('label')
assert not under['prev'][0].get('disabled') and not under['next'][0].get('disabled'), 'prev/next must be enabled with a match'
ce = top['code-editor'][0]['rect']; pc = top['pane-center'][0]['rect']
assert ce[1] + ce[3] <= pc[1] + pc[3] + 0.5, f'code-editor {ce} must fit pane-center {pc}'
print('T205 find bar: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T205 acceptance: PASS"
