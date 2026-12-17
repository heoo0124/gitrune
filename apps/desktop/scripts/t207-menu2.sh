#!/usr/bin/env bash
# T-207 acceptance: the remaining menu actions are wired -- lib tests (navigate history,
# fetch/pull/push against a bare remote, worktrees listing, Edit menu 23 actions, dialog
# callback), then the real binary: --script File/OpenProject + file-dialog opens repo2;
# Tools/Worktrees writes the status line; Git/Push to a bare remote works (status Pushed).
# plus regressions (guarded, one level deep).
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t207.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -20
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
# two repos: repo1 opened at launch, repo2 chosen via the File → Open Project dialog
mkdir -p "$TMP/repo1" "$TMP/repo2"
for r in repo1 repo2; do
  printf 'x\n' > "$TMP/$r/a.txt"
  ( cd "$TMP/$r" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
done
# bare remote for Git/Push
mkdir -p "$TMP/remote.git"; git -C "$TMP/remote.git" init -q --bare -b main
git -C "$TMP/repo1" remote add origin "$TMP/remote.git"
# 1) File/OpenProject → dialog answers repo2
cat > "$TMP/open.json" <<JSON
[
  {"t": 0.30, "menu": "File/OpenProject"},
  {"t": 0.50, "type": "file-dialog", "path": "$TMP/repo2"}
]
JSON
./target/debug/gitrune-desktop --open "$TMP/repo1" --script "$TMP/open.json" --tree "$TMP/open-tree.json" --size 1200x800 > "$TMP/open.log" 2>&1; echo "File/OpenProject+file-dialog exit=$?"
# 2) Tools/Worktrees → status line lists the main worktree
printf '[{"t": 0.30, "menu": "Tools/Worktrees"}]\n' > "$TMP/wt.json"
./target/debug/gitrune-desktop --open "$TMP/repo1" --script "$TMP/wt.json" --tree "$TMP/wt-tree.json" --size 1200x800 > "$TMP/wt.log" 2>&1; echo "Tools/Worktrees exit=$?"
# 3) Git/Push → pushes main to origin (bare), status Pushed
printf '[{"t": 0.30, "menu": "Git/Commit"}]\n' > /dev/null
printf '[{"t": 0.30, "menu": "Git/Push"}]\n' > "$TMP/push.json"
./target/debug/gitrune-desktop --open "$TMP/repo1" --script "$TMP/push.json" --tree "$TMP/push-tree.json" --size 1200x800 > "$TMP/push.log" 2>&1; echo "Git/Push exit=$?"
python3 - "$TMP" <<'PY' || exit 1
import json, os, subprocess, sys
T = sys.argv[1]
def load(n): return json.load(open(os.path.join(T, n)))
def bykey(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
def texts(e):
    out = []
    for f in ('text', 'label'):
        v = e.get(f)
        if v: out.append(v)
    return ' '.join(out)
op = load('open-tree.json'); ob = bykey(op)
assert op['warnings'] == [], op['warnings']
root_paths = [texts(e) for e in ob.get('workbench-root-path', [])]
print('after File/OpenProject+file-dialog: workbench-root-path =', root_paths)
assert any(os.path.basename(T.rstrip('/')) + '/repo2' in t for t in root_paths), f'repo2 must be open: {root_paths}'
wt = load('wt-tree.json'); wb = bykey(wt)
assert wt['warnings'] == [], wt['warnings']
status = ' '.join(texts(e) for e in wb.get('workbench-status', []))
print('after Tools/Worktrees: workbench-status =', status[:200])
assert 'Worktrees:' in status and '(main)' in status, status
pu = load('push-tree.json'); pb = bykey(pu)
status = ' '.join(texts(e) for e in pb.get('workbench-status', []))
print('after Git/Push: workbench-status =', status[:200])
assert status.strip() == 'Pushed', status
refs = subprocess.run(['git', '-C', os.path.join(T, 'remote.git'), 'branch', '--list'], capture_output=True, text=True).stdout
print('remote.git branches:', refs.strip())
assert 'main' in refs.split(), f'push must create main on the bare remote: {refs!r}'
# Edit menu: no direct --script check of native menu content; the lib tests assert 23 actions
print('T207 menu2 acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T207 acceptance: PASS"
