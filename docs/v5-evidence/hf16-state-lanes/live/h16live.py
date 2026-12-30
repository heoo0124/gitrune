# Hotfix-16 live evidence (READ-MOSTLY). Own-PID taskkill only; NEVER pid 9760.
# Fresh GITRUNE_RECENTS_DIR per run; demo %TEMP%\v5demo\shop-h7; light theme pinned.
# Dumps: HEAD row bare, selected lane flip by focus tap, log/commit hover lanes,
# caption-close press, Submit rest band, context menu open.
import json, os, shutil, subprocess, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h16", "live")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}

SETTINGS = '[appearance]\ntheme = "light"\n'


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(SETTINGS)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, steps, at, extra=None):
    rec = seed(tag)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    for p in (tp, os.path.join(OUT, tag + ".png")):
        if os.path.exists(p):
            os.remove(p)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(OUT, tag + ".png"),
            "--open", SHOP, "--script", sp] + (extra or [])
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
    DONE[tag] = {"rc": str(rc), "pid": p.pid, "tree": os.path.exists(tp),
                 "png": os.path.exists(os.path.join(OUT, tag + ".png")),
                 "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)


# Shared prefix: open the GIT tool window, switch to the Log tab (S5 lane).
LOG_OPEN = [
    {"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
]

# L-A: click row-1 (HEAD = row-0 stays unselected): focus-within => ACTIVE lane;
# the HEAD row keeps NO bg.
run("la", LOG_OPEN + [{"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.4}], 9.0)

# L-B: same click, then focus LEAVES the list (project-tree tap) => INACTIVE lane.
run("lb", LOG_OPEN + [
    {"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.0},
    {"t": 8.6, "type": "tap", "key": "tree-row-1", "wait_s": 1.2},
], 10.4)

# L-C: hover lane on the unselected row-1 (HEAD row-0 as the bare reference).
run("lc", LOG_OPEN + [{"t": 7.2, "type": "move", "key": "log-row-1", "wait_s": 1.4}], 9.0)

# L-D: caption close HELD (down, never released): press_fill lane beats hover_fill.
run("ld", [{"t": 2.0, "type": "down", "key": "title-bar-close", "wait_s": 1.6}], 4.2)

# L-E: commit-panel file row hover == --bg-hover solid.
run("le", [
    {"t": 1.8, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.6},
    {"t": 3.8, "type": "move", "key": "commit-row-1", "wait_s": 1.4},
], 5.6)

# L-F: Submit band rest: commit-button shows the accent (pre-fix wash #c1d9f8).
run("lf", [{"t": 1.8, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.6}], 3.8)

# L-G: log row context menu open (#5 deferral evidence lane; menu mounted, armed row state).
run("lg", LOG_OPEN + [{"t": 7.2, "type": "secondary-click", "key": "log-row-1", "wait_s": 1.2}], 9.0)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": os.path.getmtime(EXE),
               "exe_mtime_str": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
               "pids": PIDS, "runs": DONE, "never_pids": [9760]}, f, indent=1)
print("ALL DONE", flush=True)
