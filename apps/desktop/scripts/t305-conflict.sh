#!/usr/bin/env bash
# T-305 acceptance: conflicts & in-progress operations -- lib tests (merge conflict shows
# workbench-operation, conflict pane, Accept Ours/Theirs, Continue, Abort, no-op messages), then
# the real binary: a repo mid-merge (made with the git CLI) opened by the app shows the
# workbench-operation indicator; --script Git/Abort aborts it (operation cleared, indicator gone,
# a.txt back to main's text); and Git/Continue on a clean repo reports "No operation in progress".
# Plus guarded one-level-deep regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t305.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
BIN=./target/debug/gitrune-desktop
mk_repo() { # mk_repo <dir>
  local r="$1"; mkdir -p "$r"
  printf 't103\n' > "$r/a.txt"
  ( cd "$r" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
}
conflict_repo() { # conflict_repo <dir>: leaves the repo mid-merge with a.txt conflicted
  local r="$1"; mk_repo "$r"
  ( cd "$r" && git checkout -q -b feature && printf 'feature\n' > a.txt && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "feature edit" && git checkout -q main && printf 'main\n' > a.txt && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "main edit" ) || exit 1
  ( cd "$r" && git -c user.name=T -c user.email=t@e merge feature >/dev/null 2>&1 || true )
  [ -f "$r/.git/MERGE_HEAD" ] || { echo "fixture: not mid-merge"; exit 1; }
}
# 1) plain repo: Git/Continue with nothing in progress reports the message
R1="$TMP/repo-clean"; mk_repo "$R1"
printf '[{"t": 0.30, "menu": "Git/Continue"}]\n' > "$TMP/cont.json"
"$BIN" --open "$R1" --script "$TMP/cont.json" --tree "$TMP/cont.tree" --size 1200x800 > "$TMP/cont.log" 2>&1; echo "Git/Continue (clean) exit=$?"
# 2) mid-merge repo: the tree shows workbench-operation + the conflicted change row; Git/Abort aborts it
R2="$TMP/repo-merge"; conflict_repo "$R2"
"$BIN" --open "$R2" --tree "$TMP/merge-base.tree" --size 1200x800 > "$TMP/merge-base.log" 2>&1; echo "mid-merge tree exit=$?"
printf '[{"t": 0.30, "menu": "Git/Abort"}]\n' > "$TMP/abort.json"
"$BIN" --open "$R2" --script "$TMP/abort.json" --tree "$TMP/abort.tree" --size 1200x800 > "$TMP/abort.log" 2>&1; echo "Git/Abort exit=$?"
python3 - "$TMP" "$R1" "$R2" <<'PY' || exit 1
import json, os, sys
T, r1, r2 = sys.argv[1], sys.argv[2], sys.argv[3]
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
def txt(e): return ' '.join(x for x in ((e.get('text') or ''), (e.get('label') or '')) if x)
ct = load('cont.tree'); cb = by(ct)
assert ct['warnings'] == [], ct['warnings']
st = ' '.join(txt(e) for e in cb.get('workbench-status', []))
print('clean repo Git/Continue status:', repr(st))
assert st == 'No operation in progress', st
assert 'workbench-operation' not in cb, 'no operation indicator on a clean repo'
mb = load('merge-base.tree'); mbb = by(mb)
assert mb['warnings'] == [], mb['warnings']
op = ' '.join(txt(e) for e in mbb.get('workbench-operation', []))
print('mid-merge topbar operation:', repr(op), '| change rows:', sorted(k for k in mbb if k.startswith('change-') and k.count('-') == 1))
assert 'merge' in op, f'workbench-operation must show the merge: {op!r}'
assert 'change-0' in mbb, 'the conflicted change row is listed'
ab = load('abort.tree'); abb = by(ab)
assert ab['warnings'] == [], ab['warnings']
st = ' '.join(txt(e) for e in abb.get('workbench-status', []))
print('after Git/Abort status:', repr(st))
assert st.startswith('Aborted'), st
assert 'workbench-operation' not in abb, 'the operation indicator is gone after abort'
assert open(os.path.join(r2, 'a.txt')).read() == 'main\n', f"a.txt is back to main's text: {open(os.path.join(r2,'a.txt')).read()!r}"
assert not os.path.exists(os.path.join(r2, '.git', 'MERGE_HEAD')), 'MERGE_HEAD gone'
print('T305 conflict acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration t302-blame t303-stash t304-changelist; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T305 acceptance: PASS"
