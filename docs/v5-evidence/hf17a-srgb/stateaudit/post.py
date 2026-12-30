# Post-fix verification: same three scenarios against the rebuilt exe (08:45:48).
import json, os, shutil, subprocess, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "outpost")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
B = os.path.join(DEMO, "shop-m12b")
os.makedirs(OUT, exist_ok=True)
PIDS = []


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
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
    with open(os.path.join(OUT, tag + ".err.txt"), "w") as err:
        p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=err, env=env)
        PIDS.append(p.pid)
        try:
            rc = p.wait(timeout=at * 6 + 120)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    print("==", tag, "rc", rc, "tree", os.path.exists(tp), flush=True)


rec = seed("ptab")
run("ptab", rec, SHOP, [
    {"t": 1.9, "type": "double-click", "key": "tree-label-3", "wait_s": 1.7},
    {"t": 3.8, "type": "double-click", "key": "tree-label-5", "wait_s": 1.7},
], 5.8)

rec = seed("pstripe")
run("pstripe", rec, SHOP, [
    {"t": 1.7, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.2},
    {"t": 3.1, "type": "move", "key": "stripe-button-project", "wait_s": 0.8},
], 4.2)

rec = seed("pgit")
run("pgit", rec, B, [
    {"t": 1.8, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.3, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
    {"t": 7.3, "type": "tap", "key": "log-row-1", "wait_s": 0.8},
], 8.6)
print("DONE")
