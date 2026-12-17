#!/usr/bin/env bash
# T-107 acceptance: CodeEditor inside pane-center -- lib tests, headless snap/tree with a Rust
# file opened via GITRUNE_OPEN_FILE, and regressions of the earlier M1 scripts.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t107.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -30
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t107"; mkdir -p "$REPO/src"
printf 'fn main() {\n    let x = 42;\n    println!("{x}");\n}\n' > "$REPO/src/lib.rs"
printf '# Demo\n' > "$REPO/README.md"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
GITRUNE_OPEN_FILE=src/lib.rs ./target/debug/gitrune-desktop --open "$REPO" --snap /tmp/t107-editor.png --size 1200x800 >/dev/null 2>&1 || { echo "snap failed"; exit 1; }
GITRUNE_OPEN_FILE=src/lib.rs ./target/debug/gitrune-desktop --open "$REPO" --tree /tmp/t107-editor-tree.json --size 1200x800 >/dev/null 2>&1 || { echo "tree failed"; exit 1; }
file /tmp/t107-editor.png
python3 - "$TMP" <<'PY' || exit 1
import json, sys
d = json.load(open('/tmp/t107-editor-tree.json'))
assert d['title'] == 'GitRune', d['title']
assert d['viewport'] == [1200.0, 800.0], d['viewport']
assert d['warnings'] == [], d['warnings']
els = d['elements']
by = {}
for e in els:
    if e.get('key'): by.setdefault(e['key'], []).append(e)
for k in ('code-editor', 'input', 'gutter-numbers', 'editor-title', 'pane-center'):
    assert k in by, f'missing {k}; keys={sorted(by)}'
assert 'center-placeholder' not in by, 'placeholder must be gone'
title = ' '.join(t for e in els if e.get('key')=='editor-title' for t in [e.get('text') or '', e.get('label') or ''])
assert 'src/lib.rs' in title, title
ed = by['code-editor'][0]['rect']; pc = by['pane-center'][0]['rect']
inp = by['input'][0]['rect']
print(f"code-editor.rect={ed} pane-center.rect={pc} input.rect={inp}")
assert ed[3] <= pc[3] + 0.5, (ed, pc)
print('T107 acceptance: PASS')
PY
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regression t102/t103"
    GITRUNE_NO_REGRESSIONS=1 bash scripts/t102-welcome.sh > "$TMP/t102.log" 2>&1; E102=$?
    GITRUNE_NO_REGRESSIONS=1 bash scripts/t103-workbench.sh > "$TMP/t103.log" 2>&1; E103=$?
    echo "t102 exit=$E102 t103 exit=$E103"
    tail -4 "$TMP/t102.log"; tail -4 "$TMP/t103.log"
    [ "$E102" -eq 0 ] && [ "$E103" -eq 0 ] || { echo "regression failed"; exit 1; }
fi
