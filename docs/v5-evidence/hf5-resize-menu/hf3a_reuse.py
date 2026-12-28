# Hotfix-3a evidence driver (named stripe mode + gap double-click collapse).
# Discipline: fresh GITRUNE_RECENTS_DIR per run; Popen + taskkill ONLY own PIDs;
# ASCII-only file; demo repo %TEMP%\v5demo\shop rebuilt fresh; 1440x900.
# Baseline (7c75bf5) trees REUSED from %TEMP%\v5crash\gap3\a1.tree.json (exe mtime
# 19:14:20 = the committed build; its results.json proves provenance).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("HF3A_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h5", "reg3a")
os.makedirs(OUT, exist_ok=True)
BASE = os.path.join(os.environ["TEMP"], "v5crash", "gap3")
REPO = os.path.join(os.environ["TEMP"], "v5demo", "shop-h5")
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

def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    posix = REPO.replace("\\", "/")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": posix, "name": "shop", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec

def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p

def run(tag, rec, args, timeout=170):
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

def load(path):
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as fp:
        return json.load(fp)

def els(t):
    return (t or {}).get("elements", [])

def rect_of(t, key):
    for e in els(t):
        if e.get("key") == key and e.get("rect"):
            return e["rect"]
    return None

def text_of(t, key):
    for e in els(t):
        if e.get("key") == key:
            return e.get("text") or e.get("label")
    return None

def keys(t):
    return set(e.get("key") for e in els(t) if e.get("key"))

def a11y_nodes(t):
    out = []
    def walk(n):
        if isinstance(n, dict):
            out.append(n)
            for c in n.get("children") or []:
                walk(c)
    walk((t or {}).get("accessibility"))
    return out

def menu_rows(t):
    roles = ("menu-item", "menuitem", "menu-item-checkbox", "menuitemcheckbox",
             "menu-item-check-box", "checkbox", "menu-item-radio", "radio")
    want = ("Hide", "Move To", "Show Tool Window Names", "Left Top", "Left Bottom", "Bottom Left",
            "Bottom Right", "Right Bottom", "Right Top", "Restore Default Layout")
    return [n for n in a11y_nodes(t) if n.get("role") in roles and n.get("name") in want]

def layout_json(rec):
    for f in sorted(os.listdir(rec)):
        if f.startswith("layout.") and f.endswith(".json"):
            with open(os.path.join(rec, f), encoding="utf-8") as fp:
                return json.load(fp), os.path.join(rec, f)
    return None, None

def settings_toml(rec):
    p = os.path.join(rec, "settings.toml")
    return open(p, encoding="utf-8").read() if os.path.exists(p) else ""

def names_on_in(rec):
    st = settings_toml(rec)
    if "showToolWindowNames" not in st:
        return None
    tail = st.split("showToolWindowNames", 1)[1][:24]
    return "true" in tail

def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:300]) if str(detail) else ""), flush=True)

def approx(a, b, tol=1.5):
    return a is not None and abs(a - b) <= tol

def tree(tag, rec, sp, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    args = ["--tree", tp, "--snap", pp, "--size", "1440x900", "--script", sp, "--at", str(at)]
    if extra:
        args += extra
    rc = run(tag, rec, args)
    return rc, load(tp)

make_repo()

# ---- E1: default regression vs the 7c75bf5 baseline dump ---------------------
rec = seed("e1")
sp = script("e1", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc, t = tree("e1", rec, sp, 1.8)
base = load(os.path.join(BASE, "a1.tree.json"))
check("E1 rc==0", rc == 0, rc)
for k in ("stripe-left", "stripe-button-project", "stripe-button-commit", "stripe-button-git",
          "stripe-right", "stripe-button-notifications", "gap-left", "side-left", "toolwindow-project"):
    check("E1 rect identical to HEAD: " + k, rect_of(t, k) == rect_of(base, k),
          "new=%s base=%s" % (rect_of(t, k), rect_of(base, k)))
check("E1 icons-only stripe width 34", rect_of(t, "stripe-left") and rect_of(t, "stripe-left")[2] == 34.0, rect_of(t, "stripe-left"))
check("E1 NO stripe-label-* in default mode", not any(k and k.startswith("stripe-label-") for k in keys(t)),
      sorted([k for k in keys(t) if k and "stripe-label" in str(k)]))
sh = rect_of(t, "stripe-handle-left")
check("E1 NEW stripe-handle-left 6px between stripe and grid", sh and sh[0] == 34.0 and sh[2] == 6.0, sh)
check("E1 grid content track unchanged (side-left x==40)", rect_of(t, "side-left") and rect_of(t, "side-left")[0] == 40.0, rect_of(t, "side-left"))

# ---- E2: Settings lane ON -> named render + persistence + fresh rerun --------
rec = seed("e2")
sp = script("e2", [
    {"t": 1.4, "type": "wheel", "key": "settings-body", "dy": -420, "wait_s": 0.8},
    {"t": 2.4, "type": "tap", "key": "set-tw-names", "wait_s": 1.2},
    {"t": 4.2, "type": "tap", "key": "settings-ok", "wait_s": 1.8},
])
rc, t = tree("e2", rec, sp, 6.0, ["--evidence-action", "toolwindow.git", "--evidence-action", "file.settings"])
check("E2 rc==0", rc == 0, rc)
sl = rect_of(t, "stripe-left")
check("E2 stripe LEFT width 60 (56+4) after settings ON", sl and sl[2] == 60.0, sl)
bp = rect_of(t, "stripe-button-project")
check("E2 named button w==56", bp and bp[2] == 56.0, bp)
check("E2 stripe-label-project mounted", rect_of(t, "stripe-label-project") is not None, rect_of(t, "stripe-label-project"))
check("E2 label text == Project", text_of(t, "stripe-label-project") == "Project", text_of(t, "stripe-label-project"))
check("E2 label text == Commit", text_of(t, "stripe-label-commit") == "Commit", text_of(t, "stripe-label-commit"))
sr = rect_of(t, "stripe-right")
check("E2 stripe RIGHT width 60 too", sr and sr[2] == 60.0, sr)
lj, ljp = layout_json(rec)
check("E2 layout json stripes persisted", lj and lj.get("stripes", {}).get("left") in (56, 56.0), lj and lj.get("stripes"))
check("E2 settings.toml showToolWindowNames=true", names_on_in(rec) is True, settings_toml(rec)[:300])
sp2 = script("e2b", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc2, t2 = tree("e2b", rec, sp2, 2.0)
sl2 = rect_of(t2, "stripe-left")
check("E2b fresh rerun still named (60)", rc2 == 0 and sl2 and sl2[2] == 60.0, sl2)
check("E2b rerun labels present", rect_of(t2, "stripe-label-project") is not None, rect_of(t2, "stripe-label-project"))

# ---- E3: stripe right-click menu rows verbatim + checked state --------------
rec = seed("e3")
sp = script("e3", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "button": "secondary", "wait_s": 1.4}])
rc, t = tree("e3", rec, sp, 3.4)
check("E3 rc==0", rc == 0, rc)
rows = menu_rows(t)
names = [n.get("name") for n in rows]
check("E3 menu top rows verbatim", names[:3] == ["Hide", "Move To", "Show Tool Window Names"], names)
nm = next((n for n in rows if n.get("name") == "Show Tool Window Names"), None)
check("E3 names row checked=FALSE (setting off)", nm is not None and "checked" not in ((nm or {}).get("states") or []), (nm or {}).get("states"))
# toggle ON through the menu row (key tap first; W8 rect=0 lesson -> keyboard fallback if FAIL)
sp = script("e3b", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-git", "button": "secondary", "wait_s": 1.2},
    {"t": 3.2, "type": "tap", "key": "stripe-menu-git-names", "wait_s": 1.8},
])
rc, t = tree("e3b", rec, sp, 5.6)
sl = rect_of(t, "stripe-left")
check("E3b menu row tap flipped names ON -> stripe 60", rc == 0 and sl and sl[2] == 60.0, sl)
check("E3b flip persisted through settings store", names_on_in(rec) is True, settings_toml(rec)[:300])
sp = script("e3c", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "button": "secondary", "wait_s": 1.4}])
rc, t = tree("e3c", rec, sp, 3.4)
nm = next((n for n in menu_rows(t) if n.get("name") == "Show Tool Window Names"), None)
check("E3c names row checked=TRUE after ON", nm is not None and "checked" in ((nm or {}).get("states") or []), (nm or {}).get("states"))
sub = [n.get("name") for n in menu_rows(t) if n.get("name") in ("Left Top", "Left Bottom", "Bottom Left", "Bottom Right", "Right Bottom", "Right Top")]
check("E3c submenu closed rows absent at rest", len(sub) == 0, sub)

# ---- E3d: Move To submenu opened by tapping the parent row (this rev's kit
# overlays carry REAL rects - W12 g08 boundary note; keyboard ArrowRight left the
# parent 'collapsed', verified in run4).
sp = script("e3d", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-git", "button": "secondary", "wait_s": 1.2},
    {"t": 3.0, "type": "tap", "key": "stripe-menu-git-move", "wait_s": 1.4},
])
rc, t = tree("e3d", rec, sp, 5.6)
rows = a11y_nodes(t)
move = [n for n in rows if n.get("name") in
        ("Left Top", "Left Bottom", "Bottom Left", "Bottom Right", "Right Bottom", "Right Top", "Restore Default Layout")]
mnames = [n.get("name") for n in move]
check("E3d submenu order verbatim", rc == 0 and mnames == ["Left Top", "Left Bottom", "Bottom Left", "Bottom Right", "Right Bottom", "Right Top", "Restore Default Layout"], mnames)
cur = next((n for n in move if n.get("name") == "Bottom Left"), None)
cst = (cur or {}).get("states") or []
check("E3d current slot (git=bottom) checked+disabled", "checked" in cst and "disabled" in cst, cst)
sepcount = len([e for e in els(t) if (e.get("key") or "").startswith("sep") and "stripe-context-menu" in str(e.get("path"))])
check("E3d separators x2 inside top menu (3 sep keys incl. submenu tail is fine)", sepcount >= 2, sepcount)

# ---- E4: StripeHandle edge drag toggles icons -> named (live + commit) -------
rec = seed("e4a")
sp = script("e4a", [
    {"t": 2.0, "type": "down", "x": 37.0, "y": 450.0},
    {"t": 2.3, "type": "move", "x": 77.0, "y": 450.0, "wait_s": 0.6},
])
rc, t = tree("e4a", rec, sp, 3.2)
sl = rect_of(t, "stripe-left")
check("E4a mid-drag LIVE named (66..76)", rc == 0 and sl and 66.0 <= sl[2] <= 76.0, sl)
check("E4a live labels mounted mid-drag", rect_of(t, "stripe-label-project") is not None, rect_of(t, "stripe-label-project"))

rec = seed("e4b")
sp = script("e4b", [{"t": 2.0, "type": "drag", "x": 37.0, "y": 450.0, "dx": 40, "dy": 0, "dur": 0.6, "wait_s": 1.4}])
rc, t = tree("e4b", rec, sp, 4.6)
sl = rect_of(t, "stripe-left")
check("E4b drag Up committed named (stripe 74=70+4)", rc == 0 and sl and approx(sl[2], 74.0), sl)
check("E4b commit wrote showToolWindowNames=true", names_on_in(rec) is True, settings_toml(rec)[:300])
lj, _ = layout_json(rec)
check("E4b layout json stripes.left=70", lj and lj.get("stripes", {}).get("left") == 70, lj and lj.get("stripes"))
sp = script("e4c", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc, t = tree("e4c", rec, sp, 2.0)
sl = rect_of(t, "stripe-left")
# NOTE (honest): the layout JSON is a WRITE-ONLY lane this rev (Hotfix-2 b2 precedent, W14
# read-back gap) -> a fresh process comes back NAMED (setting persisted = the real ask) at the
# DEFAULT 56; the dragged 70 lives on in the persisted bytes below.
# HOTFIX-4 UPDATE: this row asserted the write-only drift (60 = default) that hf4 closed;
# the CURRENT expectation is restore-on-boot 70 (+4 pad = 74), matching v5-log hf4 E2b.
check("E4c rerun RESTORES named width 74 (hf4 read-back; was: default 60)", rc == 0 and sl and sl[2] == 74.0, sl)
lj2, _ = layout_json(rec)
check("E4c stripes.left=70 survives on disk", lj2 and lj2.get("stripes", {}).get("left") == 70, lj2 and lj2.get("stripes"))

rec = seed("e4d")
sp = script("e4d", [
    {"t": 2.0, "type": "down", "x": 37.0, "y": 450.0},
    {"t": 2.3, "type": "move", "x": 60.0, "y": 450.0, "wait_s": 0.3},
    {"t": 2.8, "type": "move", "x": 50.0, "y": 450.0, "wait_s": 0.6},
])
rc, t = tree("e4d", rec, sp, 3.8)
sl = rect_of(t, "stripe-left")
check("E4d cross back below floor -> live icons-only (<=48)", rc == 0 and sl and sl[2] <= 48.0, sl)

# ---- E5: gap double-click collapse/restore + drag regression -----------------
rec = seed("e5a")
sp = script("e5a", [{"t": 2.0, "type": "double-click", "x": 283.0, "y": 450.0, "wait_s": 1.6}])
rc, t = tree("e5a", rec, sp, 4.4)
check("E5a rc==0", rc == 0, rc)
check("E5a collapsed: side-left gone", rect_of(t, "side-left") is None, rect_of(t, "side-left"))
check("E5a collapsed: gap-left stays mounted (restore reachable)", rect_of(t, "gap-left") is not None, rect_of(t, "gap-left"))
check("E5a collapsed: toolwindow-project gone", rect_of(t, "toolwindow-project") is None, rect_of(t, "toolwindow-project"))
lj, _ = layout_json(rec)
check("E5a layout json lost visible.left", lj and "left" not in (lj.get("visible") or {}), lj and lj.get("visible"))

sp = script("e5b", [
    {"t": 2.0, "type": "double-click", "x": 283.0, "y": 450.0, "wait_s": 1.4},
    # post-collapse the handle shifted left (the side column unmounted) -> key-based tap
    {"t": 4.2, "type": "double-click", "key": "gap-left", "wait_s": 1.8},
])
rc, t = tree("e5b", rec, sp, 6.8)
tw = rect_of(t, "toolwindow-project")
check("E5b restored 240->gone->240", rc == 0 and tw and approx(tw[2], 240.0, 2.0), tw)
lj, _ = layout_json(rec)
check("E5b layout json visible.left back = project", lj and lj.get("visible", {}).get("left") == "project", lj and lj.get("visible"))

rec = seed("e5c")
sp = script("e5c", [
    {"t": 1.2, "type": "tap", "key": "stripe-button-git", "wait_s": 1.4},
    {"t": 3.2, "type": "double-click", "x": 700.0, "y": 577.0, "wait_s": 1.6},
])
rc, t = tree("e5c", rec, sp, 5.6)
check("E5c bottom collapsed: toolwindow-git gone", rc == 0 and rect_of(t, "toolwindow-git") is None, rect_of(t, "toolwindow-git"))
check("E5c gap-bottom stays mounted", rect_of(t, "gap-bottom") is not None, rect_of(t, "gap-bottom"))

sp = script("e5d", [
    {"t": 1.2, "type": "tap", "key": "stripe-button-git", "wait_s": 1.4},
    {"t": 3.2, "type": "double-click", "x": 700.0, "y": 577.0, "wait_s": 1.4},
    {"t": 5.4, "type": "double-click", "key": "gap-bottom", "wait_s": 1.8},
])
rc, t = tree("e5d", rec, sp, 8.0)
g = rect_of(t, "toolwindow-git")
check("E5d bottom restored at previous height 280", rc == 0 and g and approx(g[3], 280.0, 3.0), g)

rec = seed("e5e")
sp = script("e5e", [{"t": 2.0, "type": "drag", "x": 283.0, "y": 450.0, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc, t = tree("e5e", rec, sp, 4.6)
tw = rect_of(t, "toolwindow-project")
check("E5e drag regression 240->360", rc == 0 and tw and approx(tw[2], 360.0, 3.0), tw)
lj, _ = layout_json(rec)
check("E5e persisted left=360", lj and abs((lj.get("sizes") or {}).get("left", 0) - 360) <= 1.5, lj and lj.get("sizes"))

with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
sys.exit(1 if fails else 0)
