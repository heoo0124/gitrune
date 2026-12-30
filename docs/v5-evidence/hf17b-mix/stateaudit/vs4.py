# V5 STATE audit driver #4 — the three fixes + drag-file overlay + welcome-row key.
# Own-PID kill only; never pid 18760; fresh recents per run.
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17b", "stateaudit", "out")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}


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


def run(tag, rec, repo, steps, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--script", sp, "--snap", os.path.join(OUT, tag + ".png")]
    if repo:
        argv += ["--open", repo]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "tree": os.path.exists(tp), "wall": round(time.time() - t0, 1)}
    print("==", tag, DONE[tag], flush=True)


# V1 post-fix editor tab (light): active tab pill + border should be the tab lane now.
run("v1tab", seed("v1tab"), SHOP, [
    {"t": 1.9, "type": "double-click", "key": "tree-label-3", "wait_s": 1.7},
    {"t": 3.8, "type": "double-click", "key": "tree-label-5", "wait_s": 1.6},
], 6.0)

# V2 post-fix stripes (light): project = active (open) button fill; commit hovered.
run("v2stripe", seed("v2stripe"), SHOP, [
    {"t": 1.7, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.2},
    {"t": 3.1, "type": "move", "key": "stripe-button-project", "wait_s": 0.8},
], 4.2)

# V3 post-fix git tabs (light, merge repo): active Log tab fill.
run("v3git", seed("v3git"), os.path.join(DEMO, "shop-m12b"), [
    {"t": 1.8, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.3, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
], 7.2)

# V4 welcome (light): recent row selected lane + OS drag overlay at dump time + nav hover.
rec = seed("v4wel")
recent(rec, SHOP, "shop-h7")
run("v4welcome", rec, None, [
    {"t": 2.0, "type": "tap", "key": "recent-name-0", "wait_s": 0.7},
    {"t": 3.0, "type": "drag_files", "paths": [rec.replace("\\", "/") + "/../x.txt"], "at": [900, 500]},
    {"t": 3.6, "type": "move", "key": "recent-name-0", "wait_s": 0.9},
], 4.8)

# V5 welcome nav selected (aria-current) + gear-menu keyboard-active row (dark lane).
rec = seed("v5wel", settings="[appearance]\ntheme = \"dark\"\n")
run("v5nav", rec, None, [
    {"t": 2.0, "type": "tap", "key": "welcome-nav-customize", "wait_s": 0.9},
    {"t": 3.2, "type": "move", "key": "welcome-nav-projects", "wait_s": 0.9},
], 4.4)

with open(os.path.join(OUT, "runs4.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime_str": time.strftime("%Y-%m-%d %H:%M:%S",
               time.localtime(os.path.getmtime(EXE))), "pids": PIDS, "runs": DONE}, f, indent=1)
print("ALL DONE")
