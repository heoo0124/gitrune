# Hotfix-2 gap-handle evidence driver (g02-42 length-axis 1px bug). run2.
# Discipline: fresh GITRUNE_RECENTS_DIR per run; Popen + taskkill ONLY our own PID
# (user may have other windows of the same exe open); ASCII-only file.
# Notes: launch auto-reopens the seeded recent (reopenLastProject default true) -> the
# workbench is live from t~0.5; no tap needed. Sizes are NOT read back on launch (the
# layout.*.json write-only lane is by design) -> cross-process proof = persisted bytes.
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("GAP3_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.environ.get("GAP3_OUT") or os.path.join(os.environ["TEMP"], "v5crash", "gap3")
os.makedirs(OUT, exist_ok=True)
REPO = os.path.join(os.environ["TEMP"], "v5demo", "shop")
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RESULTS = []
PIDS = []

def git(repo, *args):
    r = subprocess.run(["git", "-C", repo] + GITARGS + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s" % (list(args), r.stderr)
    return r.stdout

def make_repo():
    shutil.rmtree(REPO, ignore_errors=True)
    os.makedirs(os.path.join(REPO, "src"), exist_ok=True)
    def w(rel, txt):
        with open(os.path.join(REPO, rel), "w", newline="\n", encoding="utf-8") as f:
            f.write(txt)
    w("README.md", "# shop\n")
    w("src/main.rs", "fn main() {}\n")
    w("src/cart.rs", "pub fn cart() {}\n")
    git(REPO, "init", "-q", "-b", "main")
    git(REPO, "config", "core.autocrlf", "false")
    git(REPO, "add", "-A")
    git(REPO, "commit", "-q", "-m", "base")
    w("notes.txt", "untracked note\n")

def seed_recents(tag, keep=False):
    rec = os.path.join(OUT, "rec-" + tag)
    if not keep:
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if keep:
        return rec
    posix = REPO.replace("\\", "/")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": posix, "name": "shop", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec

def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p

def run(tag, rec, args, timeout=150):
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    out = open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen([EXE] + args, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = p.wait(timeout=30)
        print("TIMEOUT-KILLED %s" % tag, flush=True)
    out.close(); err.close()
    print("[rc=%s] %s" % (rc, tag), flush=True)
    return rc

def load(tag):
    f = os.path.join(OUT, tag + ".tree.json")
    if not os.path.exists(f):
        return None
    with open(f, encoding="utf-8") as fp:
        return json.load(fp)

def els(t):
    return (t or {}).get("elements", [])

def rect_of(t, key):
    for e in els(t):
        if e.get("key") == key and e.get("rect"):
            return e["rect"]
    return None

def a11y_of(t, key):
    def walk(n):
        if isinstance(n, dict):
            if n.get("key") == key:
                return n
            for c in n.get("children") or []:
                r = walk(c)
                if r:
                    return r
        return None
    return walk((t or {}).get("accessibility"))

def layout_sizes(rec):
    for f in sorted(os.listdir(rec)):
        if f.startswith("layout.") and f.endswith(".json"):
            with open(os.path.join(rec, f), encoding="utf-8") as fp:
                j = json.load(fp)
            return j.get("sizes", {}), os.path.join(rec, f)
    return None, None

def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:300]) if str(detail) else ""), flush=True)

def approx(a, b, tol=4.0):
    return a is not None and abs(a - b) <= tol

make_repo()

# ---- a1: baseline workbench dump, gap-left length axis ----------------------
rec = seed_recents("a1")
sp = script("a1", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc = run("a1", rec, ["--tree", os.path.join(OUT, "a1.tree.json"), "--snap", os.path.join(OUT, "a1.png"),
    "--size", "1440x900", "--script", sp, "--at", "1.6"])
t = load("a1")
gl = rect_of(t, "gap-left")
ga = a11y_of(t, "gap-left")
check("a1 rc==0", rc == 0, rc)
check("a1 gap-left present", gl is not None, gl)
check("a1 gap-left h >= 700 (was 1.0)", gl and gl[3] >= 700.0, gl)
check("a1 gap-left w == 6 (thickness kept)", gl and approx(gl[2], 6.0, 0.6), gl)
tw = rect_of(t, "toolwindow-project")
check("a1 toolwindow-project w ~ 240 (default)", tw and approx(tw[2], 240.0), tw)
check("a1 mid point [283,450] inside gap-left", gl and gl[0] <= 283 <= gl[0] + gl[2] and gl[1] <= 450 <= gl[1] + gl[3], gl)
check("a1 a11y splitter role", ga and ga.get("role") == "splitter", ga and ga.get("role"))

# ---- a2: after stripe-button-git tap, gap-bottom length axis -----------------
rec = seed_recents("a2")
sp = script("a2", [{"t": 1.2, "type": "tap", "key": "stripe-button-git", "wait_s": 1.2}])
rc = run("a2", rec, ["--tree", os.path.join(OUT, "a2.tree.json"), "--snap", os.path.join(OUT, "a2.png"),
    "--size", "1440x900", "--script", sp, "--at", "3.2"])
t = load("a2")
gb = rect_of(t, "gap-bottom")
check("a2 rc==0", rc == 0, rc)
check("a2 gap-bottom present after git tap", gb is not None, gb)
check("a2 gap-bottom w >= 1000 (was 1.0)", gb and gb[2] >= 1000.0, gb)
check("a2 gap-bottom h == 6 (thickness kept)", gb and approx(gb[3], 6.0, 0.6), gb)
gitr = rect_of(t, "toolwindow-git")
check("a2 toolwindow-git present", gitr is not None, gitr)

# ---- b: MID-LINE drag [283,450] dx=120 -> 240 -> 360, persisted -------------
rec = seed_recents("b1")
sp = script("b1", [{"t": 2.0, "type": "drag", "x": 283, "y": 450, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc = run("b1", rec, ["--tree", os.path.join(OUT, "b1.tree.json"), "--snap", os.path.join(OUT, "b1.png"),
    "--size", "1440x900", "--script", sp, "--at", "4.6"])
t = load("b1")
tw = rect_of(t, "toolwindow-project")
check("b1 rc==0", rc == 0, rc)
check("b1 mid-line drag -> toolwindow-project w 240->360 (was no-op)", tw and approx(tw[2], 360.0), tw)
sz, laypath = layout_sizes(rec)
check("b1 layout.*.json exists", laypath is not None, laypath)
check("b1 persisted left=360", sz and sz.get("left") in (359, 360, 361), sz)
# cross-process rerun, SAME recents dir: fresh process reopens the project; the dump
# proves no-crash + the file survives; the persisted BYTES prove 360 (write-only lane NOTE).
sp = script("b2", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc = run("b2", rec, ["--tree", os.path.join(OUT, "b2.tree.json"), "--size", "1440x900", "--script", sp, "--at", "1.6"])
sz2, _ = layout_sizes(rec)
check("b2 cross-process rerun rc==0 + file still left=360", rc == 0 and sz2 and sz2.get("left") in (359, 360, 361), sz2)

# ---- c: bottom mid drag -> git height +80 (rect-driven y from a2) -----------
gx = 700.0
gy = (gb[1] + gb[3] / 2.0) if gb else 577.0
h0 = gitr[3] if gitr else None
rec = seed_recents("c1")
sp = script("c1", [{"t": 1.2, "type": "tap", "key": "stripe-button-git", "wait_s": 1.0},
    {"t": 3.0, "type": "drag", "x": gx, "y": gy, "dx": 0, "dy": -80, "dur": 0.6, "wait_s": 1.2}])
rc = run("c1", rec, ["--tree", os.path.join(OUT, "c1.tree.json"), "--snap", os.path.join(OUT, "c1.png"),
    "--size", "1440x900", "--script", sp, "--at", "4.9"])
t = load("c1")
gb1 = rect_of(t, "gap-bottom")
gitr2 = rect_of(t, "toolwindow-git")
check("c1 rc==0", rc == 0, rc)
check("c1 bottom mid drag dy=-80 -> git h %s -> ~+%d" % (h0, 80),
      h0 is not None and gitr2 and approx(gitr2[3], h0 + 80, 6.0), "before=%s after=%s at [%s,%s]" % (h0, gitr2 and gitr2[3], gx, gy))
szc, _ = layout_sizes(rec)
check("c1 bottom size persisted ~%d" % ((h0 or 0) + 80), szc and approx(szc.get("bottom"), (h0 or 0) + 80, 6.0), szc)

# ---- d: key-based + old-top-zone drag regression -----------------------------
rec = seed_recents("d1")
sp = script("d1", [{"t": 2.0, "type": "drag", "key": "gap-left", "dx": 60, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc = run("d1", rec, ["--tree", os.path.join(OUT, "d1.tree.json"), "--size", "1440x900", "--script", sp, "--at", "4.4"])
tw = rect_of(load("d1"), "toolwindow-project")
check("d1 key-based gap-left drag (center) 240->300", rc == 0 and tw and approx(tw[2], 300.0), tw)

rec = seed_recents("d2")
top_y = (gl[1] + 2 if gl else 42)
sp = script("d2", [{"t": 2.0, "type": "drag", "x": 283, "y": top_y, "dx": 50, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc = run("d2", rec, ["--tree", os.path.join(OUT, "d2.tree.json"), "--size", "1440x900", "--script", sp, "--at", "4.4"])
tw = rect_of(load("d2"), "toolwindow-project")
check("d2 old top-zone point drag still works 240->290", rc == 0 and tw and approx(tw[2], 290.0), tw)

with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
sys.exit(1 if fails else 0)
