# Hotfix-13 live dump evidence driver (lane: docs/v5-evidence/metrics-audit/vm1.py).
# Discipline: fresh GITRUNE_RECENTS_DIR per scenario; Popen + taskkill OWN pids only;
# user windows NEVER touched; NO git writes to E:\AIProjects\gitrune; demo repo =
# %TEMP%\v5demo\shop-h7 (pristine). One --tree dump per scenario at the final --at.
# Scenarios:
#   h13split  open a.txt working diff (tree dbl-click lane per vm1 r3) in SPLIT (default)
#             -> divider band 30 between halves; toolbar 40; row pitch 22; fold band carries gutter.
#   h13uni    same diff switched to UNIFIED via the gear-menu? no menu headless -- instead open
#             the ws.txt diff (1 hunk, fewer rows) and probe -l rows pitch 22 + toolbar 40.
# Asserts >=12; writes results.json + prints a table. ASCII-only.
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("H13_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h14")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []
ROWS = []


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    if os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, sp, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp]
    argv += ["--open", SHOP]
    if sp:
        argv += ["--script", sp]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(tag)
    out = open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    t0 = time.time()
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
    out.close(); err.close()
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, os.path.exists(tp), round(time.time() - t0, 1)), flush=True)
    return tp


def nodes(tree, key):
    return [e for e in tree.get("elements", []) if str(e.get("key") or "") == key]


def rect(tree, key):
    for e in nodes(tree, key):
        r = e.get("rect")
        if r:
            return [float(x) for x in r]
    return None


def chk(name, expect, got, tol=0.75, cite=""):
    ok = got is not None and abs(got - expect) <= tol
    ROWS.append({"check": name, "expect": expect, "got": got, "ok": ok, "cite": cite})
    print("%-46s expect %-8s got %-10s %s  %s" % (name, expect, got, "PASS" if ok else "FAIL", cite), flush=True)
    return ok


def load(tp):
    return json.load(open(tp, encoding="utf-8-sig")) if os.path.exists(tp) else None


print("exe mtime:", time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))), flush=True)

# h13split: open src/main.rs diff (modified; multi-hunk) in split mode via the commit panel,
# vm1 r3 lane: stripe-commit -> double-click commit-label-1.
sp = script("h13split", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
    {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
])
t = load(run("h13split", sp, 10.5))
if t:
    tb = rect(t, "editor-host-tab-toolbar")
    # #3 toolbar band 40 (DiffEditor.module.css:13 --h-header tokens.css:259)
    chk("split: toolbar h", 40.0, tb[3] if tb else None, cite="css:13/tokens:259")
    # labels band stays 24 (--h-row css:54)
    lb = rect(t, "editor-host-tab-labels")
    chk("split: labels h", 24.0, lb[3] if lb else None, cite="css:51-54")
    # #8 row pitch 22 on split rows (css row r0/r1 y-delta)
    r0 = rect(t, "editor-host-tab-r0")
    r1 = rect(t, "editor-host-tab-r1")
    chk("split: row h", 22.0, r0[3] if r0 else None, cite="cm.ts:326 --lh-code tokens:251")
    if r0 and r1:
        chk("split: row pitch dy", 22.0, r1[1] - r0[1], cite="same")
    # #2 divider between the halves: width 30, x abuts L, R starts at dv+30
    l0 = rect(t, "editor-host-tab-r0-L")
    dv = rect(t, "editor-host-tab-r0-div")
    rr = rect(t, "editor-host-tab-r0-R")
    if dv:
        chk("split: divider w", 30.0, dv[2], cite="css:233-236 width:30")
        chk("split: divider h == row", 22.0, dv[3], cite="row band")
    if l0 and dv:
        chk("split: L abuts divider", 0.0, dv[0] - (l0[0] + l0[2]), cite="flush right of L")
    if dv and rr:
        chk("split: divider abuts R", 0.0, rr[0] - (dv[0] + dv[2]), cite="flush left of R")
    if l0 and dv and rr:
        # split widths sum: pane + 30 + pane == row band width
        rw = rect(t, "editor-host-tab-r0")
        sumw = l0[2] + dv[2] + rr[2]
        chk("split: widths sum == band", rw[2] if rw else None, sumw, cite="no overflow/gap")
        pane = (rw[2] - 30.0) / 2.0 if rw else None
        chk("split: pane == (w-30)/2", pane, l0[2], cite="split_layout contract")
    # fold band carries the gutter too (a.txt main.rs hunk margins: top gap may be small;
    # probe gap-1 if present, else gap-0)
    for gi in (1, 0):
        gdv = rect(t, "editor-host-tab-gap-%d-div" % gi)
        if gdv:
            chk("split: fold-band gutter w", 30.0, gdv[2], cite="gap-%d divider" % gi)
            if dv:
                chk("split: gutter x continuous", dv[0], gdv[0], cite="rows vs fold lane")
            break
else:
    chk("split tree present", 1, None, cite="driver")

# h13uni: unified rows via the diff tab + gear toggle is menu-driven (no headless setter);
# instead open the SMALL ws/eoltarget diff and probe unified lane keys by switching the
# persisted options file: pre-seed recents dir with diff-options.json mode=unified.
def seed_uni(tag):
    rec = seed(tag)
    with open(os.path.join(rec, "diff-options.json"), "w", encoding="utf-8") as f:
        json.dump({"mode": "unified", "ignore": "none", "highlight": "words",
                   "collapse": True, "syncScroll": True, "alignChanges": False}, f)
    return rec


tp = os.path.join(OUT, "h13uni.tree.json")
if os.path.exists(tp):
    os.remove(tp)
sp = script("h13uni", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
    {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
])
rec = seed_uni("h13uni")
env = dict(os.environ)
env["GITRUNE_RECENTS_DIR"] = rec
argv = [EXE, "--size", "1440x900", "--at", "10.5", "--fps", "240", "--tree", tp,
        "--open", SHOP, "--script", sp]
out = open(os.path.join(OUT, "h13uni.out.txt"), "w", encoding="utf-8")
err = open(os.path.join(OUT, "h13uni.err.txt"), "w", encoding="utf-8")
p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
PIDS.append(p.pid)
try:
    rc = p.wait(timeout=60 * 6)
except subprocess.TimeoutExpired:
    subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
    rc = "TIMEOUT"
out.close(); err.close()
print("== h13uni rc=%s tree=%s" % (rc, os.path.exists(tp)), flush=True)
t = load(tp)
if t:
    tb = rect(t, "editor-host-tab-toolbar")
    chk("unified: toolbar h", 40.0, tb[3] if tb else None, cite="css:13")
    l0 = rect(t, "editor-host-tab-l0")
    l1 = rect(t, "editor-host-tab-l1")
    chk("unified: row h", 22.0, l0[3] if l0 else None, cite="cm.ts:326")
    if l0 and l1:
        chk("unified: nold pitch", 22.0, l1[1] - l0[1], cite="row pitch 22")
    n0 = rect(t, "editor-host-tab-l0-nold")
    n1 = rect(t, "editor-host-tab-l1-nold")
    if n0 and n1:
        chk("unified: two nold dy", 22.0, n1[1] - n0[1], cite="adjacent number labels")
    # unified mode must NOT paint a divider (full-width rows)
    dv = rect(t, "editor-host-tab-l0-div")
    ROWS.append({"check": "unified: no divider cell", "expect": None, "got": dv, "ok": dv is None,
                 "cite": "mode==Unified branch"})
    print("%-46s expect %-8s got %-10s %s" % ("unified: no divider cell", None, dv, "PASS" if dv is None else "FAIL"))
else:
    chk("unified tree present", 1, None, cite="driver")

with open(os.path.join(OUT, "h13-regress-runs.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": os.path.getmtime(EXE), "pids": PIDS}, f, indent=1)
npass = sum(1 for r in ROWS if r["ok"])
with open(os.path.join(OUT, "h13-regress-results.json"), "w", encoding="utf-8") as f:
    json.dump({"rows": ROWS, "pass": npass, "total": len(ROWS)}, f, indent=1)
print("SUMMARY %d/%d" % (npass, len(ROWS)), flush=True)
print("ALL DONE", flush=True)


