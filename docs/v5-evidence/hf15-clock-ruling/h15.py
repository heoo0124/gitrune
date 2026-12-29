# Hotfix-15 LIVE dump evidence driver (lane: docs/v5-evidence/hf14-cheap-constants/h14.py).
# Discipline: fresh GITRUNE_RECENTS_DIR per scenario; Popen + taskkill OWN pid only; user
# window pid 18760 NEVER touched; NO git writes; demo repo %TEMP%\v5demo\shop-h7 (pristine).
# Proves the AUDIT #5 clock-item metric on the NEW debug exe: the status-clock label now ends
# 14px from the window edge (bar pad-right 10 + .item pad 4) inside an .item box.
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("H15_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
BASE = os.path.join(os.environ["TEMP"], "v5h15")
OUT = os.path.join(BASE, "live")
DEMO = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []
ROWS = []


def seed(name):
    rec = os.path.join(OUT, name + ".rec")
    if os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8") as f:
        f.write("[general]\nreopenLastProject = false\n")
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(name, repo, rec, sp, at, extra=None):
    tp = os.path.join(OUT, name + ".tree.json")
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--open", repo, "--script", sp]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    env["GITRUNE_VERSION"] = "0c8c2a9+h15-clock"
    out = open(os.path.join(OUT, name + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, name + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    t0 = time.time()
    try:
        rc = p.wait(timeout=at * 6 + 180)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
    out.close(); err.close()
    print("== %s rc=%s tree=%s wall=%ss" % (name, rc, os.path.exists(tp),
                                            round(time.time() - t0, 1)), flush=True)
    return tp


def load(tp):
    return json.load(open(tp, encoding="utf-8-sig")) if tp and os.path.exists(tp) else None


def els(tree):
    return tree.get("elements") or []


def node(tree, key):
    for e in els(tree):
        if str(e.get("key") or "") == key:
            return e
    return None


def rect(tree, key):
    e = node(tree, key)
    r = e.get("rect") if e else None
    return [float(x) for x in r] if r else None


def chk(name, expect, got, tol, cite=""):
    ok = got is not None and abs(got - expect) <= tol
    ROWS.append({"check": name, "expect": expect, "got": got, "tol": tol, "ok": bool(ok), "cite": cite})
    print("%-46s expect %-7s got %-11s %s  %s" % (name, expect, got, "PASS" if ok else "FAIL", cite), flush=True)
    return ok


def chkname(name, ok, detail, cite=""):
    ROWS.append({"check": name, "expect": True, "got": detail, "ok": bool(ok), "cite": cite})
    print("%-46s %s  (%s)  %s" % (name, "PASS" if ok else "FAIL", detail, cite), flush=True)


print("exe:", EXE, "mtime:",
      time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))), flush=True)

# Open the project so the status bar (Route::Workbench) mounts. The tap step is the vm1 r0
# "look at the frame" boot lane; the dump rides --at 6.0 (after the step's 2.6s).
sp = script("h15clk", [{"t": 1.6, "type": "tap", "key": "workbench-frame", "wait_s": 1.0}])
tp = run("h15clk", DEMO, seed("h15clk"), sp, 6.0)
tree = load(tp)
if tree is None:
    print("NO TREE — aborting")
else:
    keys = set(str(e.get("key") or "") for e in els(tree))
    chkname("status-bar mounted", "status-bar" in keys, "bar in tree")
    chkname("status-clock ITEM mounted (hotfix-15)", "status-clock" in keys, "item box key present")
    chkname("status-clock-text label mounted", "status-clock-text" in keys, "inner label key present")
    bar = rect(tree, "status-bar")
    item = rect(tree, "status-clock")
    lbl = rect(tree, "status-clock-text")
    print("bar:", bar, "item:", item, "lbl:", lbl, flush=True)
    if bar:
        chk("bar height = 34 (StatusBar.module.css:3)", 34.0, bar[3], 0.05, "calc(30+4)")
    if bar and lbl:
        # THE metric: label right edge 14 from window edge (bar pad 10 + item pad 4).
        win_right = bar[0] + bar[2]
        chk("clock label right inset = 14 (AUDIT #5 spec)", 14.0, win_right - (lbl[0] + lbl[2]), 0.75,
            "css:8 pad-right 10 + :29 item pad 4")
    if item and lbl:
        chk("item left pad = 4 (.item padding)", 4.0, lbl[0] - item[0], 0.05, "StatusBar.module.css:29")
        chk("item right pad = 4 (.item padding)", 4.0, (item[0] + item[2]) - (lbl[0] + lbl[2]), 0.05,
            "StatusBar.module.css:29")
    if bar and item:
        win_right = bar[0] + bar[2]
        chk("item box ends at bar pad-right 10", 10.0, win_right - (item[0] + item[2]), 0.75, "css:8")
        chk("item centred vertically in bar", (bar[3] - item[3]) / 2.0, item[1] - bar[1], 0.75,
            "align-items:center")

fails = [r for r in ROWS if not r["ok"]]
res = {"wave": "hotfix-15 clock item", "exe": EXE,
       "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
       "repo": DEMO, "checks": len(ROWS), "fails": len(fails), "rows": ROWS}
with open(os.path.join(BASE, "results.json"), "w", encoding="utf-8") as f:
    json.dump(res, f, indent=1)
print("== checks=%d fails=%d -> %s" % (len(ROWS), len(fails), os.path.join(BASE, "results.json")), flush=True)
for p in PIDS:
    subprocess.run(["taskkill", "/PID", str(p), "/T", "/F"], capture_output=True)
print("killed own pids:", PIDS, flush=True)
