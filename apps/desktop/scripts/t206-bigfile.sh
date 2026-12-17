#!/usr/bin/env bash
# T-206 acceptance (big-file stress, R-10): lib test opens a 20,000-line file and scrolls it;
# the real (debug) binary opens the same file with GITRUNE_OPEN_FILE, /usr/bin/time -l records
# wall time and max RSS, the tree proves the scroll viewport is bounded while the CodeEditor's
# inner input is a full-content-height layout box; a --script wheel scroll moves the gutter.
# Numbers are printed (T2 data) and the R-10 honesty note is echoed. Plus regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t206.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -20
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
cargo test --lib big_file_20k -- --nocapture 2>&1 | grep -E '^\[T-206\]|test result' | tee "$TMP/bigtest.log"
REPO="$TMP/repo-t206"; mkdir -p "$REPO/src"
python3 - "$REPO/src/big.rs" <<'PY'
import sys
with open(sys.argv[1], 'w') as f:
    for i in range(20000):
        f.write(f"pub fn line_{i:05}() -> usize {{ {i} }}\n")
PY
BYTES=$(wc -c < "$REPO/src/big.rs" | tr -d ' ')
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
echo "big.rs bytes=$BYTES lines=$(wc -l < "$REPO/src/big.rs" | tr -d ' ')"
# 1) open the 20k-line file with the real binary (GITRUNE_OPEN_FILE) — time + max RSS
GITRUNE_OPEN_FILE=src/big.rs /usr/bin/time -l ./target/debug/gitrune-desktop --open "$REPO" --tree "$TMP/big-tree.json" --size 1200x800 > "$TMP/open.log" 2>&1
echo "big-file open exit=$?"
grep -E '^rune: [0-9]+ frames|^rune: frame cpu p99|maximum resident|real' "$TMP/open.log" | tee "$TMP/open.stats"
# 2) wheel scroll via --script
cat > "$TMP/scroll.json" <<'JSON'
[
  {"t": 0.50, "type": "wheel", "x": 700, "y": 300, "dy": -600},
  {"t": 0.70, "type": "wheel", "x": 700, "y": 300, "dy": -600},
  {"t": 0.90, "type": "wheel", "x": 700, "y": 300, "dy": -600},
  {"t": 1.10, "type": "wheel", "x": 700, "y": 300, "dy": -600},
  {"t": 1.30, "type": "wheel", "x": 700, "y": 300, "dy": -600},
  {"t": 1.50, "type": "wheel", "x": 700, "y": 300, "dy": -600}
]
JSON
GITRUNE_OPEN_FILE=src/big.rs /usr/bin/time -l ./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/scroll.json" --tree "$TMP/scroll-tree.json" --size 1200x800 > "$TMP/scroll.log" 2>&1
echo "big-file scroll exit=$?"
grep -E '^rune: frame cpu p99|^rune: animating frames|maximum resident|real' "$TMP/scroll.log" | tee "$TMP/scroll.stats"
python3 - "$TMP" "$BYTES" <<'PY' || exit 1
import json, os, re, sys
T, BYTES = sys.argv[1], int(sys.argv[2])
def load(n): return json.load(open(os.path.join(T, n)))
def bykey(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
def stats(log):
    s = open(os.path.join(T, log), encoding='utf-8', errors='replace').read()
    out = {}
    m = re.search(r'first frame ([0-9.]+) ms', s)
    if m: out['first_frame_ms'] = float(m.group(1))
    m = re.search(r'over budget (\d+) of (\d+) frames', s)
    if m: out['over_budget'] = (int(m.group(1)), int(m.group(2)))
    m = re.search(r'(\d+)\s+maximum resident set size', s)
    if m: out['max_rss_mb'] = round(int(m.group(1)) / 1048576.0, 1)
    m = re.search(r'([0-9.]+) real', s)
    if m: out['real_s'] = float(m.group(1))
    return out
op = load('big-tree.json'); ob = bykey(op)
assert op['title'] == 'GitRune' and op['viewport'] == [1200.0, 800.0] and op['warnings'] == [], (op['title'], op['viewport'], op['warnings'])
for k in ('code-editor', 'scroll', 'gutter-numbers', 'input', 'editor-tabs', 't-src/big.rs'):
    assert k in ob, f'missing {k} in big tree; keys sample={sorted(ob)[:40]}'
scroll_r = ob['scroll'][0]['rect']; input_r = ob['input'][0]['rect']; gutter_r = ob['gutter-numbers'][0]['rect']
input_len = len(ob['input'][0].get('text') or '')
gutter_len = len(ob['gutter-numbers'][0].get('text') or '')
st = stats('open.log')
print('T206 big open metrics:', st, '| tree_bytes', os.path.getsize(os.path.join(T, 'big-tree.json')), '| elements', len(op['elements']))
print('T206 rects: scroll', scroll_r, 'input', input_r, 'gutter', gutter_r, '| input.text.len', input_len, 'gutter.text.len', gutter_len)
assert input_len == BYTES, f'editor model must hold the whole file: {input_len} != {BYTES}'
assert scroll_r[3] <= 480.5, f'the scroll viewport must stay bounded: {scroll_r}'
assert input_r[3] > 300000.0 and gutter_r[3] > 300000.0, f'R-10: inner input/gutter are full-content-height layout boxes: input {input_r} gutter {gutter_r}'
assert 'first_frame_ms' in st and st['first_frame_ms'] < 5000.0, st
assert st.get('max_rss_mb', 1e9) < 1500.0, st
assert st.get('real_s', 1e9) < 30.0, st
sc = load('scroll-tree.json'); sb = bykey(sc)
assert sc['warnings'] == [], sc['warnings']
g0 = gutter_r[1]; g1 = sb['gutter-numbers'][0]['rect'][1]; i1 = sb['input'][0]['rect'][1]; s2 = sb['scroll'][0]['rect']
sst = stats('scroll.log')
print('T206 scroll metrics:', sst, '| gutter.y', g0, '->', g1, '| input.y', i1, '| scroll.rect', s2)
assert s2[3] <= 480.5, f'scroll viewport still bounded after wheel: {s2}'
assert g1 < g0 - 1.0 and i1 < -1.0, f'wheel must scroll the 20k-line document: gutter.y {g0} -> {g1}, input.y {i1}'
assert len(sb['gutter-numbers'][0].get('text') or '') == gutter_len, 'gutter keeps every line number (R-10: not virtualized)'
assert 'max_rss_mb' in sst and sst['max_rss_mb'] < 1500.0, sst
print('R-10 note: CodeEditor (pin 0519b5b2) lays out the whole file (360,018pt input, 20k gutter numbers) and clips it with a 480pt scroll viewport; debug-build numbers above; openable and scrollable at 20k lines, frame p99 during wheel scroll is over the 16.67ms budget (see scroll stats).')
print('T206 bigfile acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t207-menu2; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T206 acceptance: PASS"
