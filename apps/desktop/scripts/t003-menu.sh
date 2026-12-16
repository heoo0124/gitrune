#!/usr/bin/env bash
# T-003 acceptance (headless part): build the native-menu probe bin (`t003_menu`), run its
# assertions, dispatch `{"menu":"Git/Commit"}` through Rune's headless script runner, and
# verify the window tree shows the menu callback actually ran.
#
# 真实窗口 / 原生菜单栏弹出（无参数启动、CoreGraphics 查询、顶部菜单栏截图）：
# 锁屏环境（CGSSessionScreenIsLocked=1）未验证，见 v3-m0-log。本脚本不包含那一段。
set -uo pipefail

cd "$(dirname "$0")/.."

SCRIPT=/tmp/t003-menu-script.json
TREE=/tmp/t003-menu-tree.json
LOG=/tmp/t003-headless-run.log

fail() {
  echo "T003 FAILED: $*" >&2
  exit 1
}

echo "== (1) cargo build --bin t003_menu --locked =="
cargo build --bin t003_menu --locked 2>&1 | tail -3
status=${PIPESTATUS[0]}
if [ "$status" -ne 0 ]; then fail "cargo build exited $status"; fi

echo "== (2) cargo test --bin t003_menu --locked -- --nocapture =="
cargo test --bin t003_menu --locked -- --nocapture 2>&1 | tail -20
status=${PIPESTATUS[0]}
if [ "$status" -ne 0 ]; then fail "cargo test exited $status"; fi

echo "== (3) headless script dispatch: menu Git/Commit =="
printf '%s\n' '[{"t":0.05,"menu":"Git/Commit"}]' > "$SCRIPT"
echo "script: $(cat "$SCRIPT")"
rm -f "$TREE"
./target/debug/t003_menu --script "$SCRIPT" --tree "$TREE" --size 900x600 > "$LOG" 2>&1
status=$?
tail -6 "$LOG"
if [ "$status" -ne 0 ]; then fail "headless run exited $status (log: $LOG)"; fi
if [ ! -s "$TREE" ]; then fail "tree was not written: $TREE (log: $LOG)"; fi

echo "== (4) assert tree contents =="
python3 - "$TREE" <<'PY'
import json
import sys

path = sys.argv[1]
try:
    with open(path) as f:
        tree = json.load(f)
except Exception as e:
    print(f"FAIL cannot read tree {path}: {e}", file=sys.stderr)
    sys.exit(1)

by_key = {e["key"]: e for e in tree.get("elements", []) if e.get("key")}
failures = []


def check(cond, msg):
    print(("ok   " if cond else "FAIL ") + msg)
    if not cond:
        failures.append(msg)


last = by_key.get("last-action", {})
count = by_key.get("action-count", {})
check(last.get("text") == "Last action: Git/Commit",
      f"last-action.text = {last.get('text')!r} (want 'Last action: Git/Commit')")
check(count.get("text") == "Actions fired: 1",
      f"action-count.text = {count.get('text')!r} (want 'Actions fired: 1')")
check(tree.get("title") == "GitRune",
      f"title = {tree.get('title')!r} (want 'GitRune')")
check(tree.get("warnings") == [],
      f"warnings = {tree.get('warnings')!r} (want [])")

if failures:
    print(f"{len(failures)} tree assertion(s) failed (tree: {path})", file=sys.stderr)
    sys.exit(1)
PY
status=$?
if [ "$status" -ne 0 ]; then fail "tree assertions failed (tree: $TREE)"; fi

echo "T003 HEADLESS DISPATCH OK"
