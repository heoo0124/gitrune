#!/usr/bin/env bash
# T-307: M3 integration acceptance. Real-binary sessions driven only through --script / --tree,
# one group per M3 feature, then the 24 acceptance/regression scripts one level deep:
#   A) T-301 shortcuts: two tabs, cmd-W closes the active one; shift-cmd-S saves; cmd-0 resets zoom.
#   B) T-302 blame: Tools/Blame -> blame-pane rows (7-char id, author, summary).
#   C) T-303 stash: Git/StashChanges -> Git/StashList -> Stash tab row -> Pop restores the edit.
#   D) T-304 changelists: cl-new -> All -> change-0 -> cl-move -> .gitrune/changelists.json.
#   E) T-305 conflicts: repo mid-merge -> workbench-operation -> Git/Abort restores main.
#   F) T-306 PRs: fake gh on PATH -> Tools/PullRequests -> PR tab rows.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t307.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
BIN="$(pwd)/target/debug/gitrune-desktop"
PASS=0; FAILED=0
ok() { echo "  PASS $1"; PASS=$((PASS+1)); }
bad() { echo "  FAIL $1"; FAILED=$((FAILED+1)); }
py() { python3 - "$@"; }
mkrepo() { # mkrepo <dir>: a committed repo with src/lib.rs, a.txt, main.rs
  local r="$1"; mkdir -p "$r/src"
  printf 'fn one() {}\nfn two() {}\n' > "$r/src/lib.rs"
  printf 'one\n' > "$r/a.txt"
  printf 'fn main() {}\n' > "$r/src/main.rs"
  ( cd "$r" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
}

# ---------- A) T-301 shortcuts ----------
echo "== A) T-301 shortcuts (cmd-W, shift-cmd-S, cmd-0)"
RA="$TMP/ra"; mkrepo "$RA"
cat > "$TMP/a.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 0.80, "type": "tap", "key": "src/main.rs"},
  {"t": 1.20, "type": "key", "name": "w", "cmd": true},
  {"t": 1.70, "type": "tap", "key": "code-editor"},
  {"t": 1.90, "type": "type", "text": "// m3", "every": 0.02},
  {"t": 2.50, "type": "key", "name": "s", "cmd": true, "shift": true},
  {"t": 3.00, "menu": "View/ZoomIn"},
  {"t": 3.40, "type": "key", "name": "0", "cmd": true}
]
JSON
"$BIN" --open "$RA" --script "$TMP/a.json" --tree "$TMP/a.tree" --size 1200x800 > "$TMP/a.log" 2>&1; A_EXIT=$?
if [ "$A_EXIT" -eq 0 ] && py "$TMP/a.tree" "$RA" <<'PY'
import json, os, sys
d = json.load(open(sys.argv[1])); repo = sys.argv[2]
assert d['warnings'] == [], d['warnings']
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
assert 't-src/lib.rs' in by and 't-src/main.rs' not in by, f'cmd-W closed the active tab (src/main.rs): {sorted(k for k in by if k.startswith("t-"))}'
assert abs(d['viewport'][0] - 1200.0) < 0.5, f'cmd-0 reset the zoom: viewport {d["viewport"]}'
disk = open(os.path.join(repo, 'src/lib.rs')).read()
assert '// m3' in disk, f'shift-cmd-S wrote the typed edit: {disk!r}'
print('   A: one tab left (src/lib.rs), edit saved to disk, viewport back to 1200')
PY
then ok "A: T-301 shortcuts"; else bad "A: T-301 shortcuts"; fi

# ---------- B) T-302 blame ----------
echo "== B) T-302 blame (Tools/Blame)"
RB="$TMP/rb"; mkrepo "$RB"
cat > "$TMP/b.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 1.00, "menu": "Tools/Blame"}
]
JSON
"$BIN" --open "$RB" --script "$TMP/b.json" --tree "$TMP/b.tree" --size 1200x800 > "$TMP/b.log" 2>&1; B_EXIT=$?
if [ "$B_EXIT" -eq 0 ] && py "$TMP/b.tree" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d['warnings'] == [], d['warnings']
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
for k in ('blame-pane', 'blame-title', 'blame-row-0', 'blame-row-0-id', 'blame-row-0-author', 'blame-row-0-summary', 'blame-row-1'):
    assert k in by, f'missing {k}: {sorted(k for k in by if k.startswith("blame"))}'
title = ' '.join((e.get('text') or '') for e in by['blame-title'])
rid = by['blame-row-0-id'][0].get('text') or ''
author = by['blame-row-0-author'][0].get('text') or ''
summary = by['blame-row-0-summary'][0].get('text') or ''
print('   B: blame title', repr(title), '| row0', repr(rid), repr(author), repr(summary))
assert 'src/lib.rs' in title and len(rid) == 7 and author == 'T' and summary == 'init', (title, rid, author, summary)
PY
then ok "B: T-302 blame"; else bad "B: T-302 blame"; fi

# ---------- C) T-303 stash ----------
echo "== C) T-303 stash (StashChanges / StashList / Pop)"
RC="$TMP/rc"; mkrepo "$RC"
printf 'one\ntwo\n' > "$RC/a.txt"
printf '[{"t": 0.30, "menu": "Git/StashChanges"}]\n' > "$TMP/c1.json"
"$BIN" --open "$RC" --script "$TMP/c1.json" --tree "$TMP/c1.tree" --size 1200x800 > "$TMP/c1.log" 2>&1; C1=$?
printf '[{"t": 0.30, "menu": "Git/StashList"}, {"t": 0.90, "type": "tap", "key": "stash-row-0-pop"}]\n' > "$TMP/c2.json"
"$BIN" --open "$RC" --script "$TMP/c2.json" --tree "$TMP/c2.tree" --size 1200x800 > "$TMP/c2.log" 2>&1; C2=$?
C_STASH=$(git -C "$RC" stash list | wc -l | tr -d ' ')
C_DISK=$(cat "$RC/a.txt")
if [ "$C1" -eq 0 ] && [ "$C2" -eq 0 ] && [ "$C_STASH" = "0" ] && [ "$C_DISK" = "$(printf 'one\ntwo')" ]; then
  ok "C: T-303 stash (push -> list -> pop restored a.txt, stash list 0)"
else
  bad "C: T-303 stash (exits $C1/$C2, stash=$C_STASH, a.txt=$(printf '%q' "$C_DISK"))"
fi

# ---------- D) T-304 changelists ----------
echo "== D) T-304 changelists (cl-new / All / change-0 / cl-move)"
RD="$TMP/rd"; mkrepo "$RD"
printf 'b\n' > "$RD/b.txt"; printf 'c\n' > "$RD/c.txt"
cat > "$TMP/d.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "cl-new"},
  {"t": 0.80, "type": "tap", "key": "cl-chip-all"},
  {"t": 1.20, "type": "tap", "key": "change-0"},
  {"t": 1.80, "type": "tap", "key": "cl-move"}
]
JSON
"$BIN" --open "$RD" --script "$TMP/d.json" --tree "$TMP/d.tree" --size 1200x800 > "$TMP/d.log" 2>&1; D_EXIT=$?
if [ "$D_EXIT" -eq 0 ] && [ -f "$RD/.gitrune/changelists.json" ] && py "$TMP/d.tree" "$RD" <<'PY'
import json, os, sys
d = json.load(open(sys.argv[1])); repo = sys.argv[2]
assert d['warnings'] == [], d['warnings']
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
st = ' '.join((e.get('text') or '') for e in by.get('workbench-status', []))
print('   D: status', repr(st))
assert st.startswith('Moved ') and st.endswith('Changelist 2'), st
state = json.load(open(os.path.join(repo, '.gitrune', 'changelists.json')))
assert [l['id'] for l in state['lists']] == ['default', 'cl-2'], state['lists']
assert state['active'] == 'cl-2', state['active']
moved = st[len('Moved '):].split(' to ')[0]
assert state['files'].get(moved) == 'cl-2', state['files']
assert 'cl-chip-cl-2' in by, 'the new changelist chip is rendered'
PY
then ok "D: T-304 changelists"; else bad "D: T-304 changelists"; fi

# ---------- E) T-305 conflicts ----------
echo "== E) T-305 conflicts (mid-merge indicator, Git/Abort)"
RE="$TMP/re"; mkrepo "$RE"
( cd "$RE" && git checkout -q -b feature && printf 'feature\n' > a.txt && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "feature edit" && git checkout -q main && printf 'main\n' > a.txt && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "main edit" ) || exit 1
( cd "$RE" && git -c user.name=T -c user.email=t@e merge feature >/dev/null 2>&1 || true )
[ -f "$RE/.git/MERGE_HEAD" ] || { echo "fixture: not mid-merge"; exit 1; }
"$BIN" --open "$RE" --tree "$TMP/e1.tree" --size 1200x800 > "$TMP/e1.log" 2>&1; E1=$?
printf '[{"t": 0.30, "menu": "Git/Abort"}]\n' > "$TMP/e2.json"
"$BIN" --open "$RE" --script "$TMP/e2.json" --tree "$TMP/e2.tree" --size 1200x800 > "$TMP/e2.log" 2>&1; E2=$?
E_DISK=$(cat "$RE/a.txt"); E_HEAD=""; [ -f "$RE/.git/MERGE_HEAD" ] && E_HEAD="MERGE_HEAD-still-there"
if [ "$E1" -eq 0 ] && [ "$E2" -eq 0 ] && [ "$E_DISK" = "main" ] && [ -z "$E_HEAD" ] && py "$TMP/e1.tree" "$TMP/e2.tree" <<'PY'
import json, sys
def by(path):
    d = json.load(open(path)); out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    assert d['warnings'] == [], d['warnings']
    return out
m = by(sys.argv[1]); a = by(sys.argv[2])
op = ' '.join((e.get('text') or '') for e in m.get('workbench-operation', []))
print('   E: mid-merge indicator', repr(op))
assert 'merge' in op and 'change-0' in m, (op, sorted(k for k in m if k.startswith('change-')))
assert 'workbench-operation' not in a, 'the indicator is gone after abort'
st = ' '.join((e.get('text') or '') for e in a.get('workbench-status', []))
assert st.startswith('Aborted'), st
PY
then ok "E: T-305 conflicts"; else bad "E: T-305 conflicts (exits $E1/$E2, a.txt=$(printf '%q' "$E_DISK") $E_HEAD)"; fi

# ---------- F) T-306 PRs ----------
echo "== F) T-306 PR view (Tools/PullRequests with a fake gh)"
RF="$TMP/rf"; mkrepo "$RF"
mkdir -p "$TMP/bin"
cat > "$TMP/bin/gh" <<'GSH'
#!/bin/sh
echo '[{"number":9,"title":"M3 integration PR","state":"OPEN","headRefName":"m3"}]'
GSH
chmod 755 "$TMP/bin/gh"
printf '[{"t": 0.30, "menu": "Tools/PullRequests"}]\n' > "$TMP/f.json"
PATH="$TMP/bin:$PATH" "$BIN" --open "$RF" --script "$TMP/f.json" --tree "$TMP/f.tree" --size 1200x800 > "$TMP/f.log" 2>&1; F_EXIT=$?
if [ "$F_EXIT" -eq 0 ] && py "$TMP/f.tree" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d['warnings'] == [], d['warnings']
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
for k in ('pr-panel', 'pr-row-0', 'pr-row-0-number', 'pr-row-0-title', 'pr-row-0-state', 't-pr'):
    assert k in by, f'missing {k}: {sorted(k for k in by if k.startswith("pr-"))}'
num = by['pr-row-0-number'][0].get('text'); title = by['pr-row-0-title'][0].get('text'); state = by['pr-row-0-state'][0].get('text')
print('   F: pr row', repr(num), repr(title), repr(state))
assert num == '#9' and title == 'M3 integration PR' and state == 'OPEN', (num, title, state)
PY
then ok "F: T-306 PR view"; else bad "F: T-306 PR view"; fi

echo "== SUMMARY: PASS=$PASS FAILED=$FAILED"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions (guarded: one level deep)"
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration t301-shortcuts t302-blame t303-stash t304-changelist t305-conflict t306-pr; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
if [ "$FAILED" -ne 0 ]; then echo "T307 M3 integration: FAIL ($FAILED groups failed)"; exit 1; fi
echo "T307 M3 integration acceptance: PASS"
