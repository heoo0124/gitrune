# Hotfix-5 evidence driver: tool-window options menu "Resize" submenu (D-82).
# Discipline: fresh recents dir per GROUP; Popen + taskkill ONLY own PIDs (user windows
# 12384/12428/24384 NEVER touched); ASCII-only; demo copy %TEMP%\v5demo\shop-h5; 1440x900.
# Lane note: the W12 chord maps dir left->left side grow, right->right grow, top->bottom grow,
# down->bottom shrink (step 40, clamp SIZE_MIN 80..SIZE_MAX 4000). Rect proofs use the rows that
# move the observed rect: Resize Up/Down for the bottom git window, Resize Left for the left
# project window (one row == one chord, same function call).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("HF5_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h5")
os.makedirs(OUT, exist_ok=True)
REPO = os.path.join(os.environ["TEMP"], "v5demo", "shop-h5")
RESULTS = []
PIDS = []
USER_PIDS = [12384, 12428, 24384]
RECS = {}


def seed(tag, wipe=True):
    rec = os.path.join(OUT, "rec-" + tag)
    if wipe:
        shutil.rmtree(rec, ignore_errors=True)
        os.makedirs(rec, exist_ok=True)
        posix = REPO.replace("\\", "/")
        with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
            json.dump([{"path": posix, "name": "shop-h5", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    RECS[tag] = rec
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


def node_of(t, key):
    for e in els(t):
        if e.get("key") == key:
            return e
    return None


def rect_of(t, key):
    e = node_of(t, key)
    return e["rect"] if e and e.get("rect") else None


def tree(tag, rec, sp, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    args = ["--tree", tp, "--snap", pp, "--size", "1440x900", "--script", sp, "--at", str(at)]
    if extra:
        args += extra
    rc = run(tag, rec, args)
    return rc, load(tp)


def layout_json(rec):
    for f in sorted(os.listdir(rec)):
        if f.startswith("layout.") and f.endswith(".json"):
            with open(os.path.join(rec, f), encoding="utf-8") as fp:
                return json.load(fp), os.path.join(rec, f)
    return None, None


def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:300]) if str(detail) else ""), flush=True)


def approx(a, b, tol=1.5):
    return a is not None and abs(a - b) <= tol


class Clock:
    """Explicit monotone step times (the runner sorts by t; chain = 0.7/0.7/1.0 waits)."""

    def __init__(self, t):
        self.t = t

    def step(self, wait, **kw):
        ev = {"t": round(self.t, 2)}
        ev.update(kw)
        self.t += wait
        return ev


STEP = 40.0
OPEN_GIT = {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.2}


def menu_rows(tag, tw, rows, c, open_wait=0.8, sub_wait=0.8, row_wait=1.0):
    """Append [open tw-options, open Resize, tap each row] to a step list on clock c."""
    out = []
    c.t += 0.2
    out.append(c.step(open_wait, **{"type": "tap", "key": "tw-%s-options" % tw}))
    out.append(c.step(sub_wait, **{"type": "tap", "key": "tw-%s-opt-resize" % tw}))
    for r in rows:
        out.append(c.step(row_wait, **{"type": "tap", "key": "tw-%s-opt-resize-%s" % (tw, r)}))
    return out


# ---- E1: menu order + Resize submenu structure (bottom git window) ---------------------------
rec = seed("e1")
sp = script("e1a", [OPEN_GIT])
rc, t = tree("e1a", rec, sp, 4.0)
gw = rect_of(t, "toolwindow-git")
check("E1a rc==0 git window shown at default bottom 280", rc == 0 and gw and approx(gw[3], 280.0, 3.0), gw)

sp = script("e1b", [OPEN_GIT, {"t": 2.6, "type": "tap", "key": "tw-git-options", "wait_s": 1.0}])
rc, t = tree("e1b", rec, sp, 5.0)
ys = {}
for k in ["tw-git-opt-move", "tw-git-opt-resize", "tw-git-opt-maximize", "tw-git-opt-hide"]:
    r = rect_of(t, k)
    check("E1b row %s mounted with rect" % k, r is not None, r)
    ys[k] = r[1] if r else None
seq = ["tw-git-opt-move", "tw-git-opt-resize", "tw-git-opt-maximize", "tw-git-opt-hide"]
check("E1b order Move<Resize<Maximize<Hide", all(ys[a] is not None and ys[a] < ys[b] for a, b in zip(seq, seq[1:])), ys)
names = [ (node_of(t, k) or {}).get("label") for k in seq ]
check("E1b labels verbatim [Move To, Resize, Maximize, Hide]",
      names == ["Move To", "Resize", "Maximize", "Hide"], names)

sp = script("e1c", [OPEN_GIT,
    {"t": 2.6, "type": "tap", "key": "tw-git-options", "wait_s": 0.9},
    {"t": 3.7, "type": "tap", "key": "tw-git-opt-resize", "wait_s": 1.1}])
rc, t = tree("e1c", rec, sp, 6.2)
sub = {}
for d in ["left", "right", "up", "down"]:
    k = "tw-git-opt-resize-" + d
    e = node_of(t, k)
    sub[d] = e.get("rect") if e else None
    check("E1c submenu row %s has real rect" % k, sub[d] is not None, sub[d])
labels = [(node_of(t, "tw-git-opt-resize-" + d) or {}).get("label") for d in ["left", "right", "up", "down"]]
check("E1c row labels [Resize Left, Resize Right, Resize Up, Resize Down]",
      labels == ["Resize Left", "Resize Right", "Resize Up", "Resize Down"], labels)
ys4 = [sub[d][1] for d in ["left", "right", "up", "down"] if sub[d]]
check("E1c rows ordered top->bottom", ys4 == sorted(ys4) and len(ys4) == 4, ys4)
par = node_of(t, "tw-git-opt-resize") or {}
check("E1c parent row aria expanded", par.get("expanded") is True, par.get("expanded"))
rowdown = node_of(t, "tw-git-opt-resize-down") or {}
check("E1c rows ENABLED (no disabled flag)", rowdown.get("disabled") is not True, rowdown.get("disabled"))

# ---- E2: Resize Up x3 on the bottom window = +3*step height + json ----------------------------
rec = seed("e2")
c = Clock(2.8)
steps = [OPEN_GIT]
for _ in range(3):
    steps += menu_rows("e2", "git", ["up"], c)
sp = script("e2a", steps)
rc, t = tree("e2a", rec, sp, c.t + 1.6)
gw = rect_of(t, "toolwindow-git")
check("E2a rc==0 after 3x Resize Up", rc == 0, rc)
check("E2a git height 280 -> 400 (=+3*40)", gw and approx(gw[3], 280.0 + 3 * STEP, 3.0), gw)
lj, _ = layout_json(rec)
check("E2a layout json sizes.bottom==400", lj and approx((lj.get("sizes") or {}).get("bottom"), 400.0),
      lj and lj.get("sizes"))

# ---- E2b: Resize Left x3 widens the LEFT side (project) + json --------------------------------
rec = seed("e2b")
c = Clock(2.8)
steps = [OPEN_GIT]
for _ in range(3):
    steps += menu_rows("e2b", "project", ["left"], c)
sp = script("e2b", steps)
rc, t = tree("e2b", rec, sp, c.t + 1.6)
pw = rect_of(t, "toolwindow-project")
check("E2b project width 240 -> 360 via Resize Left x3", rc == 0 and pw and approx(pw[2], 360.0, 3.0), pw)
lj, _ = layout_json(rec)
check("E2b layout json sizes.left==360", lj and approx((lj.get("sizes") or {}).get("left"), 360.0),
      lj and lj.get("sizes"))

# ---- E3: 10x Resize Down clamps at the bottom splitter floor (90), row stays enabled -----------
rec = seed("e3")
c = Clock(2.8)
steps = [OPEN_GIT]
for _ in range(10):
    steps += menu_rows("e3", "git", ["down"], c, open_wait=0.7, sub_wait=0.7, row_wait=0.8)
steps += menu_rows("e3", "git", [], c, open_wait=0.7, sub_wait=0.9)  # reopen menu+submenu, no tap
sp = script("e3a", steps)
rc, t = tree("e3a", rec, sp, c.t + 1.6)
gw = rect_of(t, "toolwindow-git")
check("E3a 10x Resize Down clamps: git height == 90 (MIN_BOTTOM), still mounted",
      rc == 0 and gw and approx(gw[3], 90.0, 2.0), gw)
lj, _ = layout_json(rec)
check("E3a json sizes.bottom==90 (no negative, survives the read-back floor)",
      lj and approx((lj.get("sizes") or {}).get("bottom"), 90.0), lj and lj.get("sizes"))
rowup = node_of(t, "tw-git-opt-resize-up") or {}
check("E3a at the clamp the submenu row is still enabled",
      rowup.get("rect") is not None and rowup.get("disabled") is not True, rowup.get("disabled"))

# ---- E4: chord equivalence ------------------------------------------------------------------
# The chord's action id through the REAL dispatch funnel (--evidence-action, main.rs drains it
# into app::dispatch = the same call the keyboard arm makes; hf4 E5b precedent) vs the menu row:
# identical +40 rect delta. NOTE: the physical Ctrl+Alt+Shift+<arrow> strokes are SHARED in the
# reference keymap with code.moveElementLeft/Right (ts:103/104) and vcs.prev/nextChange
# (ts:300/301); toolwindow.resize* (ts:303-306) only wins them under when: toolWindowFocus, which
# is the shell's declared W14 focus-model gap, so this shell's arrow arms dispatch the other ids
# (unchanged, correct per "later entry wins while its when holds"). ARM equality is pinned in the
# unit tests: route("toolwindow.resizeX") and the row handler call the same resize_toolwindow(dir).
rec = seed("e4")
sp = script("e4a", [OPEN_GIT, {"t": 2.6, "focus_key": "workbench-frame"}])
rc, t = tree("e4a", rec, sp, 4.4, ["--evidence-action", "toolwindow.resizeUp"])
gh1 = rect_of(t, "toolwindow-git")
check("E4a chord action via dispatch funnel grows git 280 -> 320", rc == 0 and gh1 and approx(gh1[3], 320.0, 3.0), gh1)
# E4b gets a FRESH dir (default 280) so the delta is comparable step-for-step.
rec4b = seed("e4b")
sp = script("e4b", [OPEN_GIT,
    {"t": 2.6, "type": "tap", "key": "tw-git-options", "wait_s": 0.8},
    {"t": 4.8, "type": "tap", "key": "tw-git-opt-resize", "wait_s": 0.8},
    {"t": 5.8, "type": "tap", "key": "tw-git-opt-resize-up", "wait_s": 1.2}])
rc, t = tree("e4b", rec4b, sp, 7.4)
gh2 = rect_of(t, "toolwindow-git")
check("E4b menu row Resize Up from defaults -> 320 (equal to the chord's result)",
      rc == 0 and gh2 and approx(gh2[3], 320.0, 3.0), (gh1, gh2))
# E4c: same dir as E4a -> the funnel result persisted and restored, then the row adds a step.
sp = script("e4c", [OPEN_GIT,
    {"t": 2.6, "type": "tap", "key": "tw-git-options", "wait_s": 0.8},
    {"t": 4.8, "type": "tap", "key": "tw-git-opt-resize", "wait_s": 0.8},
    {"t": 5.8, "type": "tap", "key": "tw-git-opt-resize-up", "wait_s": 1.2}])
rc, t = tree("e4c", rec, sp, 7.4)
gh3 = rect_of(t, "toolwindow-git")
check("E4c row on the restored 320 -> 360 (chord step == row step, cross-process)",
      rc == 0 and gh3 and approx(gh3[3], 360.0, 3.0), gh3)

# ---- E5: regressions - Move To 6 slots + checked current, Maximize label toggle ----------------
rec = seed("e5")
sp = script("e5a", [OPEN_GIT,
    {"t": 2.6, "type": "tap", "key": "tw-git-options", "wait_s": 0.8},
    {"t": 3.6, "type": "tap", "key": "tw-git-opt-move", "wait_s": 1.1}])
rc, t = tree("e5a", rec, sp, 6.0)
slots = ["left", "left-split", "bottom", "bottom-split", "right", "right-split"]
present = [s for s in slots if rect_of(t, "tw-git-opt-move-" + s) is not None]
check("E5a Move To submenu still 6 slots", rc == 0 and len(present) == 6, present)
cur = node_of(t, "tw-git-opt-move-bottom") or {}
check("E5a current slot bottom checked+disabled", cur.get("disabled") is True and cur.get("itemSelected") is True,
      {k: cur.get(k) for k in ["disabled", "itemSelected"]})
sp = script("e5b", [OPEN_GIT,
    {"t": 2.6, "type": "tap", "key": "tw-git-options", "wait_s": 0.8},
    {"t": 3.6, "type": "tap", "key": "tw-git-opt-maximize", "wait_s": 1.0},
    {"t": 4.8, "type": "tap", "key": "tw-git-options", "wait_s": 1.0}])
rc, t = tree("e5b", rec, sp, 7.0)
mx = node_of(t, "tw-git-opt-maximize") or {}
check("E5b Maximize toggles to Restore Size after pick", rc == 0 and mx.get("label") == "Restore Size", mx.get("label"))

# ---- E6: restart persistence (fresh process, SAME rec dirs as e3 / e2b) ------------------------
rc, t = tree("e6a", RECS["e3"], script("e6a", [{"t": 0.5, "focus_key": "workbench-frame"}]), 2.2)
gw = rect_of(t, "toolwindow-git")
check("E6a fresh process restores the clamped git height 90 (no drift)", rc == 0 and gw and approx(gw[3], 90.0, 2.0), gw)
rc, t = tree("e6b", RECS["e2b"], script("e6b", [{"t": 0.5, "focus_key": "workbench-frame"}]), 2.2)
pw = rect_of(t, "toolwindow-project")
check("E6b fresh process restores resized project width 360", rc == 0 and pw and approx(pw[2], 360.0, 2.0), pw)

# ---- hygiene: user windows alive, all mine exited -------------------------------------------------
alive_user = []
for pid in USER_PIDS:
    r = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid], capture_output=True, text=True)
    alive_user.append((pid, "gitrune" in r.stdout))
check("HY user windows 12384/12428/24384 untouched (alive)", all(a for _, a in alive_user), alive_user)
alive_mine = 0
for pid in PIDS:
    r = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid], capture_output=True, text=True)
    if "gitrune" in r.stdout:
        alive_mine += 1
check("HY all my spawned processes exited", alive_mine == 0, "%d still alive of %d" % (alive_mine, len(PIDS)))

with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
sys.exit(1 if fails else 0)
