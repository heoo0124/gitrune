#!/usr/bin/env bash
# T-306 acceptance (PR view, best effort): lib tests (fake gh: JSON list, missing gh, failing
# gh, garbage output, empty list, no project), then the real binary with a FAKE gh first on
# PATH: --script fires Tools/PullRequests -> PR tab shows pr-row-0* from the fake output; then
# the REAL gh against a non-GitHub directory (no remote) -> Tools/PullRequests reports an error
# in pr-error without crashing. Plus guarded one-level-deep regressions.
set -uo pipefail
cd "$(dirname "$0")/.."
TMP=$(mktemp -d /tmp/t306.XXXXXX); trap 'rm -rf "$TMP"' EXIT
export GITRUNE_RECENTS_DIR="$TMP/recents"
cargo build --lib 2>&1 | tail -1 || exit 1
cargo build --bin gitrune-desktop 2>&1 | tail -1 || exit 1
cargo test --lib 2>&1 | tee "$TMP/test.log" | tail -6
grep -q 'test result: ok' "$TMP/test.log" || { echo "lib tests failed"; exit 1; }
BIN="$(pwd)/target/debug/gitrune-desktop"
REPO="$TMP/repo"; mkdir -p "$REPO"
printf 'one\n' > "$REPO/a.txt"
( cd "$REPO" && git init -q -b main && git add -A && git -c user.name=T -c user.email=t@e commit -q -m init ) || exit 1
# 1) fake gh on PATH
mkdir -p "$TMP/bin"
cat > "$TMP/bin/gh" <<'SH'
#!/bin/sh
echo '[{"number":7,"title":"Add PR view","state":"OPEN","headRefName":"pr-view"},{"number":3,"title":"Old fix","state":"MERGED","headRefName":"old"}]'
SH
chmod 755 "$TMP/bin/gh"
printf '[{"t": 0.30, "menu": "Tools/PullRequests"}]\n' > "$TMP/pr.json"
PATH="$TMP/bin:$PATH" "$BIN" --open "$REPO" --script "$TMP/pr.json" --tree "$TMP/pr.tree" --size 1200x800 > "$TMP/pr.log" 2>&1; echo "Tools/PullRequests (fake gh) exit=$?"
# 2) real gh against a repo with no GitHub remote: reports the error in the panel
printf '[{"t": 0.30, "menu": "Tools/PullRequests"}]\n' > "$TMP/pr-real.json"
"$BIN" --open "$REPO" --script "$TMP/pr-real.json" --tree "$TMP/pr-real.tree" --size 1200x800 > "$TMP/pr-real.log" 2>&1; echo "Tools/PullRequests (real gh, no remote) exit=$?"
python3 - "$TMP" <<'PY' || exit 1
import json, os, sys
T = sys.argv[1]
def load(n): return json.load(open(os.path.join(T, n)))
def by(d):
    out = {}
    for e in d['elements']:
        k = e.get('key')
        if k: out.setdefault(k, []).append(e)
    return out
def txt(e): return ' '.join(x for x in ((e.get('text') or ''), (e.get('label') or '')) if x)
t = load('pr.tree'); b = by(t)
assert t['warnings'] == [], t['warnings']
for k in ('pr-panel', 'pr-row-0', 'pr-row-0-number', 'pr-row-0-title', 'pr-row-0-state', 'pr-row-0-head', 'pr-row-1-title'):
    assert k in b, f'missing {k}; pr keys={sorted(k for k in b if k.startswith("pr-"))}'
print('pr rows:', [(txt(b[f'pr-row-{i}-number'][0]), txt(b[f'pr-row-{i}-title'][0]), txt(b[f'pr-row-{i}-state'][0])) for i in (0, 1)])
assert txt(b['pr-row-0-number'][0]) == '#7' and txt(b['pr-row-0-title'][0]) == 'Add PR view' and txt(b['pr-row-0-state'][0]) == 'OPEN'
assert txt(b['pr-row-1-state'][0]) == 'MERGED'
assert 't-pr' in b, 'the PR tab is in the strip'
r = load('pr-real.tree'); rb = by(r)
assert r['warnings'] == [], r['warnings']
assert 'pr-panel' in rb, 'the PR panel is shown'
err = ' '.join(txt(e) for e in rb.get('pr-error', []))
print('real gh (no GitHub remote) panel text:', repr(err[:160]))
# gh run in a repo without a GitHub remote exits non-zero (or reports no PRs); either way the
# panel must not crash: it shows pr-error or pr-empty
assert 'pr-error' in rb or 'pr-empty' in rb, f'PR panel without a GitHub remote must explain itself: {sorted(k for k in rb if k.startswith("pr-"))}'
print('T306 pr acceptance: PASS')
PY
echo "--- regressions (guarded: one level deep)"
if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then
    for s in t102-welcome t103-workbench t104-tree t105-changes t106-diff t107-editor t108-save t109-commit t110-log t201-menu t202-panes t203-settings t204-tabs t205-find t206-bigfile t207-menu2 t208-m2-integration t302-blame t303-stash t304-changelist t305-conflict; do
        GITRUNE_NO_REGRESSIONS=1 bash scripts/$s.sh > "$TMP/$s.log" 2>&1; e=$?; echo "$s exit=$e"; [ "$e" -eq 0 ] || REGRESS_FAILED=1
    done
    if [ "${REGRESS_FAILED:-0}" = "1" ]; then echo "regression failed"; exit 1; fi
fi
echo "T306 acceptance: PASS"
