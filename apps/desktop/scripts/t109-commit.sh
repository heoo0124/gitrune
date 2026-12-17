#!/usr/bin/env bash
# T-109 acceptance: the commit flow -- lib tests, then the real binary: type a message into the
# Commit tab, press Commit, and verify with git log / git show (T1) that the commit exists and
# contains the files.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t109.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -40
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t109"; mkdir -p "$REPO"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
( cd "$REPO" && git config user.name "T-109" && git config user.email "t109@example.com" ) || exit 1
printf 'one\ntwo\n' > "$REPO/a.txt"
printf 'brand new\n' > "$REPO/new.txt"
cat > "$TMP/script.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "t-commit"},
  {"t": 0.60, "type": "tap", "key": "commit-message"},
  {"t": 0.80, "type": "type", "text": "T-109 scripted commit", "every": 0.02},
  {"t": 1.60, "type": "tap", "key": "btn-commit"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script.json" --snap /tmp/t109-commit.png --tree /tmp/t109-commit-tree.json --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -3 "$TMP/run.log"
echo "=== git log after the script ==="
git -C "$REPO" log --oneline --format='%h %s'
echo "=== git show --stat HEAD ==="
git -C "$REPO" show --stat --oneline HEAD | head -12
echo "=== git status ==="
git -C "$REPO" status --porcelain
python3 - "$REPO" <<'PY' || exit 1
import json, subprocess, sys
repo = sys.argv[1]
subject = subprocess.run(["git", "-C", repo, "log", "-1", "--format=%s"], capture_output=True, text=True).stdout.strip()
assert subject == "T-109 scripted commit", f"commit subject {subject!r}"
body = subprocess.run(["git", "-C", repo, "show", "--stat", "--oneline", "HEAD"], capture_output=True, text=True).stdout
assert "a.txt" in body and "new.txt" in body, body
status = subprocess.run(["git", "-C", repo, "status", "--porcelain"], capture_output=True, text=True).stdout.strip()
assert status == "", f"working tree must be clean after commit: {status!r}"
d = json.load(open('/tmp/t109-commit-tree.json'))
by = {}
for e in d['elements']:
    if e.get('key'): by.setdefault(e['key'], []).append(e)
print('commit-status text:', [e.get('text') for e in by.get('commit-status', [])])
print('T109 commit flow (T1): PASS')
PY
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    echo "--- regressions"
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T109 acceptance: PASS"
