#!/usr/bin/env bash
# T-303 acceptance: stashes -- lib tests (push/list/apply/pop/drop, clean-tree message, git
# roundtrip), then the real binary: modify a tracked file, fire Git/StashChanges (status
# "Stashed N file(s)", file back to HEAD, .git has a stash), open Git/StashList (stash-panel +
# stash-row-0*), press the row's Pop button (edit restored, entry gone), warnings []. Plus
# guarded one-level-deep regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t303.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo"; mkdir -p "$REPO/src"
printf 'one\n' > "$REPO/a.txt"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
BIN=./target/debug/gitrune-desktop
# 1) stash the modified file through the menu
printf 'one\ntwo\n' > "$REPO/a.txt"
printf '[{"t": 0.30, "menu": "Git/StashChanges"}]\n' > "$TMP/push.json"
"$BIN" --open "$REPO" --script "$TMP/push.json" --tree "$TMP/push.tree" --size 1200x800 > "$TMP/push.log" 2>&1; echo "Git/StashChanges exit=$?"
DISK_AFTER=$(cat "$REPO/a.txt")
STASH_COUNT=$(git -C "$REPO" stash list | wc -l | tr -d ' ')
echo "after stash: a.txt=$(printf '%q' "$DISK_AFTER") git stash list count=$STASH_COUNT"
# 2) the Stash tab lists it, then Pop restores the edit
printf '[{"t": 0.30, "menu": "Git/StashList"}]\n' > "$TMP/list.json"
"$BIN" --open "$REPO" --script "$TMP/list.json" --tree "$TMP/list.tree" --size 1200x800 > "$TMP/list.log" 2>&1; echo "Git/StashList exit=$?"
printf '[{"t": 0.30, "menu": "Git/StashList"}, {"t": 0.80, "type": "tap", "key": "stash-row-0-pop"}]\n' > "$TMP/pop.json"
"$BIN" --open "$REPO" --script "$TMP/pop.json" --tree "$TMP/pop.tree" --size 1200x800 > "$TMP/pop.log" 2>&1; echo "stash-row-0-pop exit=$?"
DISK_RESTORED=$(cat "$REPO/a.txt")
STASH_AFTER=$(git -C "$REPO" stash list | wc -l | tr -d ' ')
echo "after pop: a.txt=$(printf '%q' "$DISK_RESTORED") git stash list count=$STASH_AFTER"
python3 - "$TMP" "$DISK_AFTER" "$STASH_COUNT" "$DISK_RESTORED" "$STASH_AFTER" <<'PY' || exit 1
import json, os, sys
T = sys.argv[1]
disk_after, stash_count, disk_restored, stash_after = sys.argv[2], int(sys.argv[3]), sys.argv[4], int(sys.argv[5])
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
pu = load('push.tree'); pb = by(pu)
assert pu['warnings'] == [], pu['warnings']
status = ' '.join((e.get('text') or '') for e in pb.get('workbench-status', []))
print('push status:', repr(status))
assert status.startswith('Stashed '), f'Git/StashChanges status: {status!r}'
assert disk_after.strip() == 'one', f'the working tree is back to HEAD: {disk_after!r}'
assert stash_count >= 1, f'git stash list has an entry: {stash_count}'
li = load('list.tree'); lb = by(li)
assert li['warnings'] == [], li['warnings']
for k in ('stash-panel', 'stash-row-0', 'stash-row-0-id', 'stash-row-0-message', 'stash-row-0-apply', 'stash-row-0-pop', 'stash-row-0-drop'):
    assert k in lb, f'missing {k}; stash keys={sorted(k for k in lb if k.startswith("stash"))}'
print('stash row0 id:', repr(lb['stash-row-0-id'][0].get('text')), '| message:', repr(lb['stash-row-0-message'][0].get('text')))
assert 'stash@{0}' in (lb['stash-row-0-id'][0].get('text') or ''), lb['stash-row-0-id'][0].get('text')
po = load('pop.tree'); pob = by(po)
assert po['warnings'] == [], po['warnings']
assert disk_restored.strip() == 'one\ntwo', f'pop restored the edit: {disk_restored!r}'
assert stash_after == 0, f'pop dropped the entry: {stash_after}'
assert 'stash-empty' in pob, 'the empty placeholder is back after the pop'
print('T303 stash acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration t302-blame; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T303 acceptance: PASS"