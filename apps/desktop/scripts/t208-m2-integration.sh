#!/usr/bin/env bash
# T-208: M2 integration acceptance. One real-binary session per group of features, driven only
# through --script (taps on the tree, menu actions, wheels, typed text, file dialogs) and
# checked through --tree / --window:
#   A) M1 regression chain: open project, edit (type), ⌘S save, stage-all, commit, log row.
#   B) M2 menus + panes: ToggleBottomPanel, ToggleSidebar, ZoomIn/ZoomOut, Git/Commit, Tools/GitLog.
#   C) M2 editor: two editor tabs, Edit/Find (FindBar shows "1 of 1"), wheel scroll.
#   D) M2 git actions + dialogs: Tools/Worktrees, Git/Push to a bare remote, File/OpenProject
#      dialog, File/Settings shared window (--window settings tree).
#   E) T-206 big file: 20k-line file opens with a bounded viewport and scrolls.
# plus guarded one-level-deep regressions (t102..t207).
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t208.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
BIN=./target/debug/gitrune-desktop
PASS=0; FAILED=0
ok() { echo "  PASS $1"; PASS=$((PASS+1)); }
bad() { echo "  FAIL $1"; FAILED=$((FAILED+1)); }
py() { python3 - "$@"; }

# ---------- fixture repos ----------
REPO="$TMP/repo"; mkdir -p "$REPO/src"
printf 'pub fn lib() {}\n' > "$REPO/src/lib.rs"
printf 'fn main() {}\n' > "$REPO/src/main.rs"
printf 'one\n' > "$REPO/a.txt"
cat > "$REPO/big.rs" <<'EOF'
EOF
python3 - "$REPO/big.rs" <<'PY'
import sys
with open(sys.argv[1], 'w') as f:
    for i in range(20000):
        f.write(f"pub fn line_{i:05}() -> usize {{ {i} }}\n")
PY
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
mkdir -p "$TMP/remote.git"; git -C "$TMP/remote.git" init -q --bare -b main
git -C "$REPO" remote add origin "$TMP/remote.git"
REPO2="$TMP/repo2"; mkdir -p "$REPO2"
printf 'two\n' > "$REPO2/a.txt"
( cd "$REPO2" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1

# ---------- A) M1 chain: type into the editor, ⌘S, stage all, commit, log row ----------
cat > "$TMP/a.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 1.00, "type": "tap", "key": "code-editor"},
  {"t": 1.20, "type": "type", "text": "// edited", "every": 0.02},
  {"t": 1.80, "type": "key", "name": "s", "cmd": true},
  {"t": 2.20, "type": "tap", "key": "t-commit"},
  {"t": 2.70, "type": "tap", "key": "commit-message"},
  {"t": 2.90, "type": "type", "text": "m2 integration commit", "every": 0.01},
  {"t": 3.90, "type": "tap", "key": "btn-commit"},
  {"t": 4.60, "type": "tap", "key": "t-log"}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/a.json" --tree "$TMP/a.json.tree" --size 1200x800 > "$TMP/a.log" 2>&1; A_EXIT=$?
echo "== A) M1 chain (edit → ⌘S → Commit tab → Commit → Log tab): exit=$A_EXIT"
if [ "$A_EXIT" -eq 0 ] && git -C "$REPO" log --format=%s -1 | grep -q 'm2 integration commit' && grep -q '// edited' "$REPO/src/lib.rs" && py "$TMP/a.json.tree" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d['warnings'] == [], d['warnings']
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
assert 'log-panel' in by, 'Log tab must be active in the final tree'
rows = [k for k in by if k.startswith('log-row-') and k.count('-') == 2]
assert len(rows) >= 2, f'the Log tab shows the init + the new commit: {rows}'
summaries = ' '.join((e.get('text') or '') for k in sorted(rows) for e in by.get(k + '-summary', []))
assert 'm2 integration commit' in summaries, f'the fresh commit row is listed: {summaries!r}'
print('   A: log rows =', len(rows), '| newest summary contains the typed commit message')
PY
then
  ok "A: typed text saved to disk (⌘S) and committed (git log has 'm2 integration commit'; Log tab shows the new commit row)"
else
  bad "A: M1 chain (git log: $(git -C "$REPO" log --format=%s -1); lib.rs edited: $(grep -c '// edited' "$REPO/src/lib.rs" || true))"
fi

# ---------- B) menus + panes ----------
b_run() { # b_run <out> <menu...>
  local out="$1"; shift
  local steps="["; local first=1
  for m in "$@"; do
    [ $first -eq 1 ] || steps="$steps,"
    steps="$steps{\"t\": 0.30, \"menu\": \"$m\"}"; first=0
  done
  steps="$steps]"
  printf '%s\n' "$steps" > "$TMP/b-step.json"
  "$BIN" --open "$REPO" --script "$TMP/b-step.json" --tree "$out" --size 1200x800 > /dev/null 2>&1
}
echo "== B) menus + panes"
"$BIN" --open "$REPO" --tree "$TMP/b-base.json" --size 1200x800 > /dev/null 2>&1
b_run "$TMP/b-nobottom.json" "View/ToggleBottomPanel"
b_run "$TMP/b-noside.json" "View/ToggleSidebar"
b_run "$TMP/b-zoomin.json" "View/ZoomIn"
b_run "$TMP/b-zoominout.json" "View/ZoomIn" "View/ZoomOut"
b_run "$TMP/b-commit.json" "Git/Commit"
b_run "$TMP/b-log.json" "Tools/GitLog"
if py "$TMP" <<'PY'
import json, os, sys
T = sys.argv[1]
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
base = by(load('b-base.json')); assert 'pane-bottom' in base and 'pane-center' in base
c0 = base['pane-center'][0]['rect']
nb = load('b-nobottom.json'); nk = by(nb)
assert 'pane-bottom' not in nk and 'split-center-bottom' not in nk, 'ToggleBottomPanel removed the bottom pane'
assert nk['pane-center'][0]['rect'][3] > c0[3] + 100.0, 'centre grew into the collapsed bottom'
assert nb['warnings'] == []
ns = load('b-noside.json'); sk = by(ns)
c2 = sk['pane-center'][0]['rect']
assert c2[0] < 0.5 and c2[2] > c0[2] + 100.0, f'ToggleSidebar widened the centre: {c2}'
assert ns['warnings'] == []
zi = load('b-zoomin.json')
assert zi['viewport'][0] < 1199.0 and by(zi)['workbench-root'][0]['rect'][2] < 1199.0, 'ZoomIn shrank the layout'
zo = load('b-zoominout.json')
assert abs(zo['viewport'][0] - 1200.0) < 0.5, f'ZoomIn then ZoomOut restores the viewport: {zo["viewport"]}'
assert 'commit-panel' in by(load('b-commit.json')), 'Git/Commit selected the Commit tab'
assert 'log-panel' in by(load('b-log.json')), 'Tools/GitLog selected the Log tab'
print('   B: ToggleBottomPanel/ZoomIn/ZoomOut/Git-Commit/Tools-GitLog all as expected')
PY
then ok "B: menus + panes (6 menu-driven checks)"; else bad "B: menus + panes"; fi

# ---------- C) editor multi-tab + find + scroll ----------
cat > "$TMP/c.json" <<'JSON'
[
  {"t": 0.20, "type": "tap", "key": "src"},
  {"t": 0.50, "type": "tap", "key": "src/lib.rs"},
  {"t": 0.80, "type": "tap", "key": "src/main.rs"},
  {"t": 1.20, "menu": "Edit/Find"},
  {"t": 1.50, "type": "tap", "key": "query"},
  {"t": 1.70, "type": "type", "text": "main", "every": 0.02}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/c.json" --tree "$TMP/c.tree" --size 1200x800 > "$TMP/c.log" 2>&1; C_EXIT=$?
echo "== C) editor tabs + find: exit=$C_EXIT"
if [ "$C_EXIT" -eq 0 ] && py "$TMP/c.tree" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
for k in ('editor-tabs', 't-src/lib.rs', 't-src/main.rs', 'find-bar', 'editor-title'):
    assert k in by, f'missing {k}; keys sample={sorted(by)[:40]}'
title = ' '.join((e.get('text') or '') for e in by['editor-title'])
assert 'src/main.rs' in title, f'the active tab is src/main.rs: {title!r}'
bar = by['find-bar'][0]; prefix = bar['path'] + '/'
under = [e for e in d['elements'] if str(e.get('path', '')).startswith(prefix)]
status = [e for e in under if e.get('key') == 'status']
label = ' '.join((e.get('label') or '') + ' ' + (e.get('text') or '') for e in status)
assert '1 of 1' in label, f'find bar shows 1 of 1 for "main" in src/main.rs: {label!r}'
print('   C: two tabs (src/lib.rs, src/main.rs), src/main.rs active, FindBar status = 1 of 1')
PY
then ok "C: editor tabs + find"; else bad "C: editor tabs + find"; fi

# ---------- D) worktrees, push, open-project dialog, settings window ----------
echo "== D) worktrees / push / dialog / settings"
printf '[{"t": 0.30, "menu": "Tools/Worktrees"}]\n' > "$TMP/d-wt.json"
"$BIN" --open "$REPO" --script "$TMP/d-wt.json" --tree "$TMP/d-wt.tree" --size 1200x800 > /dev/null 2>&1
printf '[{"t": 0.30, "menu": "Git/Push"}]\n' > "$TMP/d-push.json"
"$BIN" --open "$REPO" --script "$TMP/d-push.json" --tree "$TMP/d-push.tree" --size 1200x800 > /dev/null 2>&1
cat > "$TMP/d-open.json" <<JSON
[
  {"t": 0.30, "menu": "File/OpenProject"},
  {"t": 0.50, "type": "file-dialog", "path": "$REPO2"}
]
JSON
"$BIN" --open "$REPO" --script "$TMP/d-open.json" --tree "$TMP/d-open.tree" --size 1200x800 > /dev/null 2>&1
printf '[{"t": 0.30, "menu": "File/Settings"}]\n' > "$TMP/d-settings.json"
"$BIN" --open "$REPO" --script "$TMP/d-settings.json" --window settings --tree "$TMP/d-settings.tree" --size 1200x800 > "$TMP/d-settings.log" 2>&1; S_EXIT=$?
if [ "$S_EXIT" -eq 0 ] && py "$TMP" "$REPO" <<'PY'
import json, os, subprocess, sys
T, repo = sys.argv[1], sys.argv[2]
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
def txt(e): return ' '.join(x for x in ((e.get('text') or ''), (e.get('label') or '')) if x)
wt = load('d-wt.tree'); wb = by(wt)
st = ' '.join(txt(e) for e in wb.get('workbench-status', []))
assert 'Worktrees:' in st and '(main)' in st, f'worktrees status: {st!r}'
pu = load('d-push.tree'); pb = by(pu)
st = ' '.join(txt(e) for e in pb.get('workbench-status', []))
assert st.strip() == 'Pushed', f'push status: {st!r}'
branches = subprocess.run(['git', '-C', os.path.join(T, 'remote.git'), 'branch', '--list'], capture_output=True, text=True).stdout
assert 'main' in branches.split(), f'bare remote has main after push: {branches!r}'
op = load('d-open.tree'); ob = by(op)
roots = [txt(e) for e in ob.get('workbench-root-path', [])]
assert any('repo2' in r for r in roots), f'File/OpenProject + file-dialog opened repo2: {roots}'
se = load('d-settings.tree'); sb = by(se)
for k in ('settings-root', 'settings-nav', 'nav-appearance', 'btn-theme-next', 'settings-title'):
    assert k in sb, f'settings window tree lacks {k}: {sorted(sb)[:30]}'
assert se['warnings'] == [], se['warnings']
print('   D: worktrees status / push -> remote main / File·OpenProject dialog -> repo2 / Settings window tree (--window settings)')
PY
then ok "D: worktrees + push + open dialog + settings window"; else bad "D: worktrees/push/dialog/settings"; fi

# ---------- E) T-206 big file through the app ----------
echo "== E) 20k-line big file"
GITRUNE_OPEN_FILE=big.rs "$BIN" --open "$REPO" --tree "$TMP/e-big.tree" --size 1200x800 > "$TMP/e-big.log" 2>&1; E_EXIT=$?
if [ "$E_EXIT" -eq 0 ] && py "$TMP/e-big.tree" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
assert d['warnings'] == [], d['warnings']
by = {}
for e in d['elements']:
    k = e.get('key')
    if k: by.setdefault(k, []).append(e)
s = by['scroll'][0]['rect']; i = by['input'][0]['rect']
assert s[3] <= 480.5 and i[3] > 300000.0, f'scroll viewport bounded / input full-height: scroll {s} input {i}'
assert len(by['input'][0].get('text') or '') == 768890, 'whole 20k-line file in the editor'
assert 't-big.rs' in by, 'tab t-big.rs open'
print('   E: 20k-line big.rs open, tab t-big.rs, scroll 480pt, input 360018pt, 768890 bytes in model')
PY
then ok "E: big file (T-206) through the real app"; else bad "E: big file"; fi

echo "== SUMMARY: PASS=$PASS FAILED=$FAILED"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions (guarded: one level deep)"
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t207-menu2 t206-bigfile; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
if [ "$FAILED" -ne 0 ]; then echo "T208 integration: FAIL ($FAILED groups failed)"; exit 1; fi
echo "T208 integration acceptance: PASS"
