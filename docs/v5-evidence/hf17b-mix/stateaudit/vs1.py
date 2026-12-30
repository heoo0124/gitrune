# V5 STATE audit driver (READ-MOSTLY). Fresh GITRUNE_RECENTS_DIR per scenario; own-PID
# taskkill only; user window 18760 NEVER touched; no git writes. Demos: %TEMP%\v5demo\shop-h7
# (pristine), shop-m12b (merge lanes for log), shop-m12c (conflict). One --tree dump per run
# at final --at; hover/press states are captured IN the same dump via script "move"/"down".
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17b", "stateaudit", "out")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
B = os.path.join(DEMO, "shop-m12b")
C = os.path.join(DEMO, "shop-m12c")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}
DROPFILE = os.path.join(OUT, "drop-me.txt")
with open(DROPFILE, "w") as f:
    f.write("drop target\n")


def seed(tag, settings=None):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if settings:
        with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
            f.write(settings)
    return rec


def recent(rec, repo, name):
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": repo.replace("\\", "/"), "name": name,
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, rec, repo, sp, at, extra=None, snap=True):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp]
    if repo:
        argv += ["--open", repo]
    if sp:
        argv += ["--script", sp]
    if snap:
        argv += ["--snap", os.path.join(OUT, tag + ".png")]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 120)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "tree": os.path.exists(tp), "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)


def esc(p):
    return p.replace("\\", "/")

ONLY = set(sys.argv[1:])
def want(t): return (not ONLY) or t in ONLY

# S1 welcome (light default): hover a recent row, hover a nav item, drag a file over content.
if want("s1"):
    rec = seed("s1")  # empty recents -> landing; recent.json seeded instead so rows exist
    recent(rec, SHOP, "shop-h7")
    steps = [
        {"t": 2.0, "type": "move", "key": "recent-row-0", "wait_s": 0.7},
        {"t": 3.2, "type": "drag_files", "paths": [esc(DROPFILE)], "at": [900, 500]},
        {"t": 4.0, "type": "move", "key": "recent-row-0", "wait_s": 0.8},
    ]
    run("s1", rec, None, script("s1", steps), 5.2)

# S2 workbench tree states (light): row1 selected + row3 hovered + row2 held-down +
# context menu open (active row under pointer, one disabled) + drop target over row4.
if want("s2"):
    rec = seed("s2")
    recent(rec, SHOP, "shop-h7")
    steps = [
        {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.8},
        {"t": 2.9, "type": "secondary-click", "key": "tree-row-2", "wait_s": 1.0},
        {"t": 4.2, "type": "move", "key": "tree-row-3", "wait_s": 1.2},
        {"t": 5.6, "type": "key", "name": "Escape", "wait_s": 0.5},
        {"t": 6.3, "type": "drag_files", "paths": [esc(DROPFILE)], "key": "tree-row-4"},
        {"t": 6.9, "type": "down", "key": "tree-row-5", "wait_s": 0.4},
    ]
    run("s2", rec, SHOP, script("s2", steps), 7.6)

# S3 editor tabs (light): open two files; tab2 active, hover tab1; status/menu? (g05).
if want("s3"):
    rec = seed("s3")
    steps = [
        {"t": 1.8, "type": "double-click", "key": "tree-label-3", "wait_s": 1.6},
        {"t": 3.6, "type": "double-click", "key": "tree-label-5", "wait_s": 1.6},
        {"t": 5.4, "type": "move", "key": "editor-tab-tab1", "wait_s": 0.9},
    ]
    run("s3", rec, SHOP, script("s3", steps), 6.6)

# S4 stripe + header icon tools (light): hover the inactive stripe button; active one's fill;
# hover a header icon-tool.
if want("s4"):
    rec = seed("s4")
    steps = [
        {"t": 1.7, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.2},
        {"t": 3.1, "type": "move", "key": "stripe-button-project", "wait_s": 0.9},
    ]
    run("s4", rec, SHOP, script("s4", steps), 4.3)

# S5 git log surface (light): select row, hover another, active filter chip, disabled button.
if want("s5"):
    rec = seed("s5")
    steps = [
        {"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
        {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
        {"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 0.7},
        {"t": 8.2, "type": "move", "key": "log-row-2", "wait_s": 0.7},
    ]
    run("s5", rec, B, script("s5", steps), 9.4)

# S6 dialog + disabled + focus (light): new-branch card (OK disabled while empty), field focus.
if want("s6"):
    rec = seed("s6")
    steps = [
        {"t": 2.0, "type": "tap", "key": "new-branch-name", "wait_s": 0.6},
        {"t": 2.9, "type": "type", "text": "x", "wait_s": 0.6},
        {"t": 3.8, "type": "key", "name": "Backspace", "wait_s": 0.6},
        {"t": 4.6, "type": "move", "key": "new-branch-create", "wait_s": 0.8},
    ]
    run("s6", rec, SHOP, script("s6", steps), 5.8,
        extra=["--evidence-action", "vcs.newBranch"])

# S7 gear menu (light): open, hover a row, disabled row.
if want("s7"):
    rec = seed("s7")
    steps = [
        {"t": 1.8, "type": "tap", "key": "gear-button", "wait_s": 1.1},
        {"t": 3.2, "type": "key", "name": "ArrowDown", "wait_s": 0.4},
        {"t": 3.9, "type": "key", "name": "ArrowDown", "wait_s": 0.4},
        {"t": 4.6, "type": "key", "name": "ArrowDown", "wait_s": 0.6},
    ]
    run("s7", rec, SHOP, script("s7", steps), 5.6)

# S8 dark lane (settings.toml theme=dark): tree states + tabs + dialog button (Submit) hover.
if want("s8"):
    rec = seed("s8", settings="[appearance]\ntheme = \"dark\"\n")
    steps = [
        {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.8},
        {"t": 2.9, "type": "double-click", "key": "tree-label-3", "wait_s": 1.6},
        {"t": 4.8, "type": "move", "key": "tree-row-3", "wait_s": 0.9},
    ]
    run("s8", rec, SHOP, script("s8", steps), 6.0)

# S9 conflict repo (light): conflict rows selected + disabled resolve buttons.
if want("s9"):
    rec = seed("s9")
    steps = [
        {"t": 1.7, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.4},
    ]
    run("s9", rec, C, script("s9", steps), 3.4, extra=["--evidence-action", "vcs.resolveConflicts"])

# S10 welcome dark nav selected (aria-current) + gear menu dark.
if want("s10"):
    rec = seed("s10", settings="[appearance]\ntheme = \"dark\"\n")
    steps = [
        {"t": 1.8, "type": "tap", "key": "welcome-nav-customize", "wait_s": 0.9},
        {"t": 3.0, "type": "move", "key": "welcome-nav-projects", "wait_s": 0.8},
    ]
    run("s10", rec, None, script("s10", steps), 4.2)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": os.path.getmtime(EXE),
               "exe_mtime_str": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
               "pids": PIDS, "runs": DONE}, f, indent=1)
print("ALL DONE", flush=True)
