#!/usr/bin/env bash
# T-104 acceptance: the project tree -- lib tests, then snap/tree of the real binary on a
# nested repo, then a --script tap on the kit Tree: expand src, click src/lib.rs, editor opens it.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t104.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -30
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t104"; mkdir -p "$REPO/src" "$REPO/docs"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
printf 'fn main() {}\n' > "$REPO/src/main.rs"
printf '# notes\n' > "$REPO/docs/notes.md"
printf '# readme\n' > "$REPO/README.md"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
./target/debug/gitrune-desktop --open "$REPO" --snap /tmp/t104-tree.png --size 1200x800 >/dev/null 2>&1 || { echo "snap failed"; exit 1; }
./target/debug/gitrune-desktop --open "$REPO" --tree /tmp/t104-tree.json --size 1200x800 >/dev/null 2>&1 || { echo "tree failed"; exit 1; }
file /tmp/t104-tree.png
python3 - <<'PY' || exit 1
import json
d = json.load(open('/tmp/t104-tree.json'))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
els = d['elements']
items = [e for e in els if e.get('role') == 'treeitem' and not e.get('exiting')]
names = [e.get('key') for e in items]
print('initial treeitems:', names)
for want in ('src', 'docs', 'README.md'):
    assert want in names, f'{want} missing from {names}'
assert 'src/lib.rs' not in names, 'children must be lazy (not visible before expand)'
assert any(e.get('key') == 'pane-left' for e in els), 'pane-left missing'
print('T104 initial-tree: PASS')
PY
cat > "$TMP/script.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "src"},
  {"t": 0.60, "type": "tap", "key": "src/lib.rs"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script.json" --tree /tmp/t104-tree-after.json --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -2 "$TMP/run.log"
python3 - <<'PY' || exit 1
import json
d = json.load(open('/tmp/t104-tree-after.json'))
els = d['elements']
names = [e.get('key') for e in els if e.get('role') == 'treeitem' and not e.get('exiting')]
title = ' '.join((e.get('text') or '') for e in els if e.get('key') == 'editor-title')
print('after taps treeitems:', names); print('editor-title:', repr(title))
assert 'src/lib.rs' in names, f'expand failed: {names}'
assert 'src/lib.rs' in title, f'editor did not open src/lib.rs: title={title!r}'
assert any(e.get('key') == 'code-editor' for e in els), 'code-editor missing'
print('T104 tree-click-opens-editor: PASS')
PY
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions"
    for s in t102-welcome t103-workbench t107-editor t108-save; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T104 acceptance: PASS"
