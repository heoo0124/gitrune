#!/usr/bin/env bash
# T-302 acceptance: Tools → Blame -- lib tests (rows per line, short id/author/summary, dirty
# buffer lines, no-file message, Back/Forward) and the real binary: --script opens src/lib.rs
# and fires the Tools/Blame menu item -> blame-pane with blame-row-0/1 and warnings [].
# Plus guarded one-level-deep regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t302.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo"; mkdir -p "$REPO/src"
printf 'fn one() {}\nfn two() {}\n' > "$REPO/src/lib.rs"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "blame fixture" ) || exit 1
cat > "$TMP/s.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 1.00, "menu": "Tools/Blame"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/s.json" --tree "$TMP/blame.tree" --size 1200x800 > "$TMP/run.log" 2>&1; echo "Tools/Blame run exit=$?"
python3 - "$TMP/blame.tree" <<'PY' || exit 1
import json, sys
d = json.load(open(sys.argv[1]))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
for k in ('blame-pane', 'blame-titlebar', 'blame-title', 'blame-list', 'blame-row-0', 'blame-row-0-id', 'blame-row-0-author', 'blame-row-0-summary', 'blame-row-1', 'blame-row-1-line'):
    assert k in by, f'missing {k}; keys sample={sorted(k for k in by if k.startswith("blame"))[:30]}'
t = ' '.join((e.get('text') or '') for e in by['blame-title'])
r0 = {p: (by[f'blame-row-0-{p}'][0].get('text') or '') for p in ('id', 'author', 'summary')}
print('blame-title:', repr(t), '| row0:', r0, '| row count:', len([k for k in by if k.startswith('blame-row-') and k.count('-') == 2]))
assert 'src/lib.rs' in t, t
assert r0['author'] == 'T' and r0['summary'] == 'blame fixture' and len(r0['id']) == 7, r0
print('T302 blame acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T302 acceptance: PASS"
