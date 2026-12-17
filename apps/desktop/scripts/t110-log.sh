#!/usr/bin/env bash
# T-110 acceptance: the Log tab -- lib tests, then the real binary: --script taps t-log and the
# tree shows the repo's commits newest-first (short id + summary), matching `git log`.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t110.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -2 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -2 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -40
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
REPO="$TMP/repo-t110"; mkdir -p "$REPO"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "first commit" ) || exit 1
printf 'two\n' > "$REPO/b.txt"
( cd "$REPO" && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "second commit" ) || exit 1
printf 'three\n' > "$REPO/c.txt"
( cd "$REPO" && git add -A && git -c user.name=T -c user.email=t@e commit -q -m "third commit" ) || exit 1
cat > "$TMP/script.json" <<'JSON'
[
  {"t": 0.30, "type": "tap", "key": "t-log"}
]
JSON
./target/debug/gitrune-desktop --open "$REPO" --script "$TMP/script.json" --snap /tmp/t110-log.png --tree /tmp/t110-log-tree.json --size 1200x800 > "$TMP/run.log" 2>&1; echo "script run exit=$?"; tail -2 "$TMP/run.log"
echo "=== git log (independent) ==="; git -C "$REPO" log --format='%h %s'
python3 - "$REPO" <<'PY' || exit 1
import json, subprocess, sys
repo = sys.argv[1]
d = json.load(open('/tmp/t110-log-tree.json'))
assert d['title'] == 'GitRune' and d['viewport'] == [1200.0, 800.0] and d['warnings'] == [], (d['title'], d['viewport'], d['warnings'])
by = {}
for e in d['elements']:
    if e.get('key'): by.setdefault(e['key'], []).append(e)
assert 'log-panel' in by, f'log-panel missing; keys={sorted(by)}'
assert 'bottom-content' not in by, 'log tab must show the log panel'
rows = sorted(k for k in by if k.startswith('log-row-') and k.count('-') == 2)
print('log rows in tree:', rows)
assert len(rows) == 3, f'expected 3 log rows, got {rows}'
summaries = [by[f'log-row-{i}-summary'][0]['text'] for i in range(3)]
ids = [by[f'log-row-{i}-id'][0]['text'] for i in range(3)]
print('summaries:', summaries); print('ids:', ids)
assert summaries == ['third commit', 'second commit', 'first commit'], summaries
git_lines = subprocess.run(['git', '-C', repo, 'log', '--format=%h %s'], capture_output=True, text=True).stdout.strip().split('\n')
full_ids = subprocess.run(['git', '-C', repo, 'rev-list', 'HEAD'], capture_output=True, text=True).stdout.strip().split('\n')
print('git log:', git_lines)
for i, line in enumerate(git_lines):
    short = line.split()[0]
    # ide_vcs::Commit.short_id is the first 8 hex chars of the 40-char commit id, while git's %h
    # abbreviates to 7 in a repo this small: both must be prefixes of the real commit id, and the
    # row id must agree with git's short id.
    assert full_ids[i].startswith(ids[i]) and len(ids[i]) >= 7, f'row {i} id {ids[i]!r} is not a prefix of {full_ids[i]!r}'
    assert full_ids[i].startswith(short), f'git short id {short!r} is not a prefix of {full_ids[i]!r}'
    assert ids[i].startswith(short), f'row {i} id {ids[i]!r} != git short id {short!r}'
    assert summaries[i] == line[len(short)+1:], f'row {i} summary mismatch: {summaries[i]!r} vs {line!r}'
print('T110 log view (T1): PASS')
PY
echo "--- regressions"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T110 acceptance: PASS"
