# Hotfix-4 evidence driver: tool-window layout READ-BACK on project open.
# Discipline (v5 lessons): fresh recents dir per GROUP (A then B reuse the SAME dir within a
# group); Popen + taskkill ONLY own PIDs; NEVER /IM; ASCII-only file; edit/python writes only;
# demo repo = %TEMP%\v5demo\shop-h5 (clone-no-hardlinks). 1440x900. reopen_last_project default
# true + seeded recent.json => every launch auto-opens the root through open_project (the lane
# that now calls load_tw_layout).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("HF4_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h5", "reg4")
os.makedirs(OUT, exist_ok=True)
REPO = os.path.join(os.environ["TEMP"], "v5demo", "shop-h5")
RESULTS = []
PIDS = []


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    posix = REPO.replace("\\", "/")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": posix, "name": "shop-h5", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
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


def keys(t):
    return set(e.get("key") for e in els(t) if e.get("key"))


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


def dump(tag, rec, at=2.0):
    # A no-op "look at the frame" run: the read-back must already be applied on the first
    # frame (open_project ran during launch, before the window paints).
    sp = script(tag, [{"t": 0.5, "focus_key": "workbench-frame"}])
    return tree(tag, rec, sp, at)


# ---- E0: default boot (no blob) => icons-only geometry, gap handle full side ----------------
rec = seed("e0")
rc, t = dump("e0", rec)
check("E0 rc==0 (fresh recents dir boots)", rc == 0, rc)
check("E0 default stripe icons-only 34", rect_of(t, "stripe-left") and rect_of(t, "stripe-left")[2] == 34.0, rect_of(t, "stripe-left"))
g = rect_of(t, "gap-left")
check("E0 gap-left mounted, length >=700 (hf2 E5a regression)", g and g[3] >= 700.0, g)
check("E0 toolwindow-project default 240", rect_of(t, "toolwindow-project") and approx(rect_of(t, "toolwindow-project")[2], 240.0, 2.0), rect_of(t, "toolwindow-project"))

# ---- E1: run A drag +120 (240->360) -> run B fresh process restores 360 ---------------------
rec = seed("e1")
sp = script("e1a", [{"t": 2.0, "type": "drag", "x": 283.0, "y": 450.0, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc, t = tree("e1a", rec, sp, 4.6)
tw = rect_of(t, "toolwindow-project")
check("E1a run A drag 240->360", rc == 0 and tw and approx(tw[2], 360.0, 3.0), tw)
lj, ljp = layout_json(rec)
check("E1a layout json sizes.left==360", lj and approx((lj.get("sizes") or {}).get("left"), 360.0), lj and lj.get("sizes"))
# run B: SAME rec dir, FRESH process, no drag -> must read 360 back (before-fix: 240).
rc, t = dump("e1b", rec)
tw = rect_of(t, "toolwindow-project")
check("E1b run B FRESH process restored 360 (before-fix 240)", rc == 0 and tw and approx(tw[2], 360.0, 2.0), tw)
# gap drag still works FROM the restored 360. (After restore the side is 360 wide, so the
# gap-left handle sits at x=400..406, not 280: grab 403.)
sp = script("e1c", [{"t": 2.0, "type": "drag", "x": 403.0, "y": 450.0, "dx": 40, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc, t = tree("e1c", rec, sp, 4.6)
tw = rect_of(t, "toolwindow-project")
check("E1c from 360 drag +40 -> 400 (restore is LIVE, not a paint-only trick)", rc == 0 and tw and approx(tw[2], 400.0, 3.0), tw)
g = rect_of(t, "gap-left")
check("E1c gap-left rect length >=700 after restore", g and g[3] >= 700.0, g)

# ---- E2: named stripe width 70 persists across restart (hf3a E4c -> PASS) -------------------
rec = seed("e2")
sp = script("e2a", [{"t": 2.0, "type": "drag", "x": 37.0, "y": 450.0, "dx": 40, "dy": 0, "dur": 0.6, "wait_s": 1.4}])
rc, t = tree("e2a", rec, sp, 4.6)
lj, _ = layout_json(rec)
check("E2a run A stripe drag committed named width 70", rc == 0 and lj and approx((lj.get("stripes") or {}).get("left"), 70.0), lj and lj.get("stripes"))
check("E2a settings showToolWindowNames ON persisted", names_on_in(rec) is True, settings_toml(rec)[:200])
rc, t = dump("e2b", rec)
sl = rect_of(t, "stripe-left")
check("E2b run B stripe width 70 RESTORED (stripe-left 74=70+4)", rc == 0 and sl and approx(sl[2], 74.0), sl)
check("E2b run B named label still mounted", rect_of(t, "stripe-label-project") is not None, rect_of(t, "stripe-label-project"))

# ---- E3: collapsed side persists (handle mounted x=40; dbl-click restores 360) --------------
rec = seed("e3")
# After the 240->360 drag the gap-left handle sits at x=400..406, so the double-click aims 403.
sp = script("e3a", [
    {"t": 2.0, "type": "drag", "x": 283.0, "y": 450.0, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.0},
    {"t": 4.0, "type": "double-click", "x": 403.0, "y": 450.0, "wait_s": 1.8},
])
rc, t = tree("e3a", rec, sp, 6.6)
check("E3a run A collapsed: toolwindow-project gone", rc == 0 and rect_of(t, "toolwindow-project") is None, rect_of(t, "toolwindow-project"))
gl = rect_of(t, "gap-left")
check("E3a collapsed side keeps gap-left mounted at x=40 (hf3a gate live)", gl and approx(gl[0], 40.0), gl)
lj, _ = layout_json(rec)
check("E3a layout json collapsed.left stash present", lj and "left" in (lj.get("collapsed") or {}), lj and lj.get("collapsed"))
check("E3a layout json collapsedSizes.left==360", lj and approx((lj.get("collapsedSizes") or {}).get("left"), 360.0), lj and lj.get("collapsedSizes"))
check("E3a visible.left empty after collapse", lj and not (lj.get("visible") or {}).get("left"), lj and lj.get("visible"))
# run B FRESH: STILL collapsed, gap-left handle mounted at x=40 (hf3a gate interplay).
rc, t = dump("e3b", rec)
check("E3b run B FRESH still collapsed (toolwindow gone)", rc == 0 and rect_of(t, "toolwindow-project") is None, rect_of(t, "toolwindow-project"))
g = rect_of(t, "gap-left")
check("E3b run B gap-left handle STILL mounted at x=40", g and approx(g[0], 40.0), g)
check("E3b run B icons-only stripe (left side collapsed, named setting OFF here) width 34", rect_of(t, "stripe-left") and approx(rect_of(t, "stripe-left")[2], 34.0), rect_of(t, "stripe-left"))
# dbl-click the mounted handle (key target) -> restores previous 360.
sp = script("e3c", [
    {"t": 0.5, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "double-click", "key": "gap-left", "wait_s": 1.8},
])
rc, t = tree("e3c", rec, sp, 4.2)
tw = rect_of(t, "toolwindow-project")
check("E3c dbl-click restored previous 360 (FROM STORE, cross-process)", rc == 0 and tw and approx(tw[2], 360.0, 2.0), tw)
check("E3c gap-left shifted back to x=400 after restore", rect_of(t, "gap-left") and approx(rect_of(t, "gap-left")[0], 400.0), rect_of(t, "gap-left"))

# ---- E4: corrupt layout json -> defaults, rc=0, next save rewrites clean --------------------
rec = seed("e4")
sp = script("e4seed", [{"t": 1.4, "type": "tap", "key": "stripe-button-git", "wait_s": 1.4}])
rc, t = tree("e4seed", rec, sp, 3.6)
lj, ljp = layout_json(rec)
check("E4seed blob exists before corruption (git shown)", rc == 0 and ljp is not None and rect_of(t, "toolwindow-git") is not None, ljp)
if ljp:
    with open(ljp, "w", encoding="utf-8") as f:
        f.write("{ this is : not valid json ]]]")
rc, t = dump("e4b", rec)
tw = rect_of(t, "toolwindow-project")
check("E4b corrupt file -> launches at defaults, rc==0 no crash", rc == 0 and tw and approx(tw[2], 240.0, 2.0), (rc, tw))
check("E4b corrupt file -> git window NOT restored (defaults visible set)", rect_of(t, "toolwindow-git") is None, rect_of(t, "toolwindow-git"))
# next change rewrites the file clean.
sp = script("e4c", [{"t": 2.0, "type": "drag", "x": 283.0, "y": 450.0, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc, t = tree("e4c", rec, sp, 4.6)
lj2, _ = layout_json(rec)
check("E4c after change the corrupt file is rewritten clean (sizes.left 360)", rc == 0 and lj2 and approx((lj2.get("sizes") or {}).get("left"), 360.0), lj2 and lj2.get("sizes"))
rc, t = dump("e4d", rec)
check("E4d clean rewrite now restores on the NEXT boot (360)", rc == 0 and rect_of(t, "toolwindow-project") and approx(rect_of(t, "toolwindow-project")[2], 360.0, 2.0), rect_of(t, "toolwindow-project"))

# ---- E5: "Restore Default Layout" action still works + persists defaults --------------------
rec = seed("e5")
sp = script("e5a", [{"t": 2.0, "type": "drag", "x": 283.0, "y": 450.0, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.0}])
rc, t = tree("e5a", rec, sp, 4.0)
check("E5a widened to 360 first", rc == 0 and rect_of(t, "toolwindow-project") and approx(rect_of(t, "toolwindow-project")[2], 360.0, 3.0), rect_of(t, "toolwindow-project"))
# The action lane: dispatch `layout.restoreDefault` through the real --evidence-action funnel.
# Hotfix-4 also fixed a pre-existing hole here: the ACTION reset the store but not the LIVE
# tw_left/right/bottom (the menu-row lane at stripe/options menus always did) — with the
# read-back wired that would have re-persisted the widened size on the next change.
sp = script("e5b", [{"t": 1.2, "focus_key": "workbench-frame"}])
rc, t = tree("e5b", rec, sp, 3.4, ["--evidence-action", "layout.restoreDefault"])
tw = rect_of(t, "toolwindow-project")
check("E5b Restore Default Layout ACTION -> toolwindow back to 240", rc == 0 and tw and approx(tw[2], 240.0, 2.0), tw)
lj, _ = layout_json(rec)
check("E5b defaults persisted to disk", lj and approx((lj.get("sizes") or {}).get("left"), 240.0), lj and lj.get("sizes"))
rc, t = dump("e5c", rec)
check("E5c fresh process still at defaults (menu action != startup restore)", rc == 0 and rect_of(t, "toolwindow-project") and approx(rect_of(t, "toolwindow-project")[2], 240.0, 2.0), rect_of(t, "toolwindow-project"))

# ---- E6: hotfix-2/3a regression teeth -------------------------------------------------------
rc, t = dump("e6", seed("e6"))
check("E6 default boot rc==0", rc == 0, rc)
check("E6 gap-bottom NOT mounted (git hidden by default)", rect_of(t, "gap-bottom") is None, rect_of(t, "gap-bottom"))
check("E6 no stripe-label-* in default icons-only", not any(k and str(k).startswith("stripe-label-") for k in keys(t)), sorted([k for k in keys(t) if k and "stripe-label" in str(k)]))

with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
sys.exit(1 if fails else 0)
