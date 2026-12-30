# V5 STATE audit driver #3 — press-held dumps, caption states, dialog button lanes,
# settings focus ring, log lanes, tab hover-by-coordinate. Own-PID kill only.
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "out")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
B = os.path.join(DEMO, "shop-m12b")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}
DROPFILE = os.path.join(OUT, "drop-me.txt")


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

# U1 welcome (light): recent row hover (key recent-0) + OS drag overlay mounted at dump time.
if want("u1"):
    rec = seed("u1")
    recent(rec, SHOP, "shop-h7")
    steps = [
        {"t": 2.0, "drag_files": {"paths": [esc(DROPFILE)], "at": [900, 500]}},
        {"t": 2.8, "type": "move", "key": "recent-0", "wait_s": 0.9},
    ]
    run("u1", rec, None, script("u1", steps), 4.0)

# U2 context menu OPEN at dump: secondary-click row2 (menu + active row), ArrowDown x2
# (keyboard-active rows), hover another row. Gives menu .active lane + disabled rows.
if want("u2"):
    rec = seed("u2")
    steps = [
        {"t": 1.9, "type": "secondary-click", "key": "tree-row-2", "wait_s": 1.0},
        {"t": 3.1, "type": "key", "name": "ArrowDown", "wait_s": 0.5},
        {"t": 3.9, "type": "key", "name": "ArrowDown", "wait_s": 0.7},
    ]
    run("u2", rec, SHOP, script("u2", steps), 5.0)

# U2p tree press HELD at dump time (down no up) -> press overlay + fill.
if want("u2p"):
    rec = seed("u2p")
    steps = [
        {"t": 1.9, "type": "tap", "key": "tree-row-1", "wait_s": 0.7},
        {"t": 2.9, "type": "down", "key": "tree-row-3"},
    ]
    run("u2p", rec, SHOP, script("u2p", steps), 3.6)

# U3a caption close HOVER (move to close center; no tap!).
if want("u3a"):
    rec = seed("u3a")
    steps = [{"t": 1.9, "type": "move", "key": "title-bar-close", "wait_s": 0.9}]
    run("u3a", rec, SHOP, script("u3a", steps), 3.0)

# U3b caption close PRESSED held (down; dump mid-hold).
if want("u3b"):
    rec = seed("u3b")
    steps = [
        {"t": 1.9, "type": "move", "key": "title-bar-close", "wait_s": 0.4},
        {"t": 2.5, "type": "down", "key": "title-bar-close"},
    ]
    run("u3b", rec, SHOP, script("u3b", steps), 3.2)

# U4 new-branch dialog: Create disabled at rest; type -> enabled; hover Create (Submit skin);
# Cancel ghost hover. Dump with all three states live.
if want("u4"):
    rec = seed("u4")
    steps = [
        {"t": 2.2, "type": "tap", "key": "new-branch-name", "wait_s": 0.5},
        {"t": 2.9, "type": "type", "text": "topic", "wait_s": 0.5},
        {"t": 3.7, "type": "move", "key": "new-branch-create", "wait_s": 0.7},
    ]
    run("u4", rec, SHOP, script("u4", steps), 4.7, extra=["--evidence-action", "vcs.newBranch"])

# U4d new-branch dialog DISABLED state dump (no typing: Create stays disabled, pointer on it).
if want("u4d"):
    rec = seed("u4d")
    steps = [{"t": 2.4, "type": "move", "key": "new-branch-create", "wait_s": 0.7}]
    run("u4d", rec, SHOP, script("u4d", steps), 3.4, extra=["--evidence-action", "vcs.newBranch"])

# U5 settings dialog: sidebar row selected (SettingsDialog.module.css:48-50) + search field
# focus ring (kit field; Tap moves focus into the field).
if want("u5"):
    rec = seed("u5")
    steps = [
        {"t": 2.2, "type": "tap", "key": "settings-search", "wait_s": 0.6},
        {"t": 3.0, "type": "tap", "key": "set-tree-editor", "wait_s": 0.8},
        {"t": 4.0, "type": "move", "key": "set-tree-appearance", "wait_s": 0.7},
    ]
    run("u5", rec, SHOP, script("u5", steps), 5.0, extra=["--evidence-action", "file.settings"])

# U6 git log (merge repo): select row1, hover row2, head-row lane, filter chip active+hover.
if want("u6"):
    rec = seed("u6")
    steps = [
        {"t": 1.8, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
        {"t": 4.3, "type": "tap", "key": "git-tab-log", "wait_s": 2.8},
        {"t": 7.4, "type": "tap", "key": "log-row-1", "wait_s": 0.7},
        {"t": 8.4, "type": "move", "at": [700.0, 300.0], "wait_s": 0.5},
        {"t": 9.1, "type": "move", "key": "log-row-2", "wait_s": 0.8},
    ]
    run("u6", rec, B, script("u6", steps), 10.2)

# U7 tabs: active tab + hover on the INACTIVE tab (by coordinate of its rect centre).
if want("u7"):
    rec = seed("u7")
    steps = [
        {"t": 1.9, "type": "double-click", "key": "tree-label-3", "wait_s": 1.7},
        {"t": 3.8, "type": "double-click", "key": "tree-label-5", "wait_s": 1.7},
        {"t": 5.7, "type": "move", "at": [320.0, 60.0], "wait_s": 0.8},
    ]
    run("u7", rec, SHOP, script("u7", steps), 6.8)

with open(os.path.join(OUT, "runs3.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "pids": PIDS, "runs": DONE}, f, indent=1)
print("ALL DONE", flush=True)
