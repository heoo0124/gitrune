# V5 STATE audit driver #2 — corrected step shapes:
#  * file drag = {"drag_files": {...}} / {"drop_files": {...}} (bare keys, NOT "type")
#  * hover targets by "at":[x,y] where element keys are volatile (tabs), by "key" elsewhere
#  * press held with {"type":"down"} (dump captures press mid-hold), released later
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "out")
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

# T1 welcome (light): recent row hover + OS file drag OVERLAY visible in the dump.
if want("t1"):
    rec = seed("t1")
    recent(rec, SHOP, "shop-h7")
    steps = [
        {"t": 2.0, "drag_files": {"paths": [esc(DROPFILE)], "at": [900, 500]}},
        {"t": 2.6, "type": "move", "key": "recent-row-0", "wait_s": 0.9},
    ]
    run("t1", rec, None, script("t1", steps), 3.8)

# T2 workbench tree (light): row1 SELECTED, row3 HOVERED, row5 HELD-DOWN (press),
# context menu open over row2 (active row + disabled rows), drop-hover on row4.
if want("t2"):
    rec = seed("t2")
    steps = [
        {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.9},
        {"t": 3.0, "type": "secondary-click", "key": "tree-row-2", "wait_s": 1.1},
        {"t": 4.4, "type": "key", "name": "Escape", "wait_s": 0.5},
        {"t": 5.1, "drag_files": {"paths": [esc(DROPFILE)], "key": "tree-row-4"}},
        {"t": 5.5, "type": "move", "key": "tree-row-3", "wait_s": 0.5},
        {"t": 6.2, "type": "down", "key": "tree-row-5"},
        {"t": 6.9, "type": "up", "key": "tree-row-5", "wait_s": 0.5},
    ]
    run("t2", rec, SHOP, script("t2", steps), 7.6)

# T3 editor tabs (light): open two files, hover the strip's first tab by coordinate.
if want("t3"):
    rec = seed("t3")
    steps = [
        {"t": 1.9, "type": "double-click", "key": "tree-label-3", "wait_s": 1.7},
        {"t": 3.8, "type": "double-click", "key": "tree-label-5", "wait_s": 1.7},
        {"t": 5.6, "type": "move", "at": [300.0, 52.0], "wait_s": 0.9},
    ]
    run("t3", rec, SHOP, script("t3", steps), 6.8)

# T6 dialog (light): new-branch card, empty field => Create disabled; type => enabled+hover.
if want("t6"):
    rec = seed("t6")
    steps = [
        {"t": 2.1, "type": "tap", "key": "new-branch-name", "wait_s": 0.6},
        {"t": 2.9, "type": "type", "text": "x", "wait_s": 0.5},
        {"t": 3.6, "type": "key", "name": "Backspace", "wait_s": 0.5},
        {"t": 4.4, "type": "move", "key": "new-branch-create", "wait_s": 0.7},
    ]
    run("t6", rec, SHOP, script("t6", steps), 5.4, extra=["--evidence-action", "vcs.newBranch"])

# T8 dark lane: tree selection + hover + active tab + stripe hover, theme=dark.
if want("t8"):
    rec = seed("t8", settings="[appearance]\ntheme = \"dark\"\n")
    steps = [
        {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.8},
        {"t": 2.9, "type": "double-click", "key": "tree-label-3", "wait_s": 1.7},
        {"t": 4.9, "type": "move", "key": "tree-row-3", "wait_s": 0.9},
    ]
    run("t8", rec, SHOP, script("t8", steps), 6.2)

with open(os.path.join(OUT, "runs2.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "pids": PIDS, "runs": DONE}, f, indent=1)
print("ALL DONE", flush=True)
