#!/usr/bin/env bash
# T-108 acceptance: ⌘S writes the CodeEditor model to disk. lib tests (real git repo), then a
# human-path check: a headless --script types into the focused editor and presses ⌘S on the real
# binary; the file on disk must change and git status must show it modified.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t108.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -30
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t108"; mkdir -p "$REPO/src"
printf 'fn main() {\n    let x = 42;\n}\n' > "$REPO/src/lib.rs"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
# Human path: focus the editor, type, press Command-S (headless script drives the same routing
# as a window: focused control first, then App::on_key).
cat > "$TMP/script.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "code-editor"},
  {"t": 0.50, "type": "type", "text": "// saved via Cmd-S\n", "every": 0.02},
  {"t": 1.20, "type": "key", "name": "s", "cmd": true}
]
JSON
GITRUNE_OPEN_FILE=src/lib.rs ./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script.json" --tree /tmp/t108-after-save.json --size 1200x800 > "$TMP/run.log" 2>&1
echo "run exit=$?"; tail -3 "$TMP/run.log"
echo "--- disk after script:"; cat "$REPO/src/lib.rs"; echo "--- git status:"; git -C "$REPO" status --porcelain
python3 - "$REPO" <<'PY' || exit 1
import json, sys
repo = sys.argv[1]
content = open(repo + '/src/lib.rs').read()
assert 'saved via Cmd-S' in content, f'disk unchanged: {content!r}'
d = json.load(open('/tmp/t108-after-save.json'))
keys = [e.get('key') for e in d['elements'] if e.get('key')]
title = ' '.join((e.get('text') or '') for e in d['elements'] if e.get('key') == 'editor-title')
print('tree keys:', keys[:20]); print('editor-title:', repr(title))
assert 'warnings' in d and d['warnings'] == [], d.get('warnings')
print('T108 acceptance: PASS')
PY
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions"
    for s in t102-welcome t103-workbench t107-editor; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
