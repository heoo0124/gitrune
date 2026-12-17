#!/usr/bin/env bash
# T-204 acceptance: editor multi-tab -- lib tests, then the real binary: --script taps open
# src/lib.rs and src/main.rs from the tree -> two editor tabs, the second active; plus regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t204.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -20
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t204"; mkdir -p "$REPO/src"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
printf 'fn main() {}\n' > "$REPO/src/main.rs"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
cat > "$TMP/s.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 0.90, "type": "tap", "key": "src/main.rs"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/s.json" --tree "$TMP/tabs.json" --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -2 "$TMP/run.log" | cut -c1-200
python3 - "$TMP/tabs.json" <<'PY' || exit 1
import json, sys
d = json.load(open(sys.argv[1]))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
for k in ('editor-tabs', 't-src/lib.rs', 't-src/main.rs', 'editor-title'):
    assert k in by, f'missing {k}; keys sample={sorted(by)[:40]}'
title = ' '.join((e.get('text') or '') for e in by['editor-title'])
print('editor-title:', repr(title))
assert 'src/main.rs' in title, f'the newly opened tab must be active: {title!r}'
sel = {k: by[k][0].get('itemSelected') for k in ('t-src/lib.rs', 't-src/main.rs')}
print('tab itemSelected:', sel)
assert sel['t-src/main.rs'] is True and not sel['t-src/lib.rs'], sel
print('T204 tabs acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T204 acceptance: PASS"
