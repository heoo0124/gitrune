# Hotfix-19 live A/B wave 2 (STANDALONE): pre-click unfocused lanes (dialog remotes +
# stash list) + menu-open-no-arm baseline. Own-PID taskkill only; NEVER pid 20596.
import json, os, shutil, subprocess, time

EXE_OLD = os.path.join(os.environ["TEMP"], "v5h19", "before.exe")
EXE_NEW = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h19", "live")
SHOPR = os.path.join(OUT, "shop-rem")
PIDS = []
DONE = {}
LIGHT = '[appearance]\ntheme = "light"\n'


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(LIGHT)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOPR.replace("\\", "/"), "name": "shop-rem",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(bin_label, exe, tag, steps, at, extra=None):
    rec = seed(tag)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    argv = [exe, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(OUT, tag + ".png"),
            "--open", SHOPR, "--script", sp] + (extra or [])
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
    DONE[bin_label + ":" + tag] = {"rc": str(rc), "pid": p.pid, "tree": os.path.exists(tp),
                                   "wall": round(time.time() - t0, 1)}
    print("== %s/%s rc=%s tree=%s wall=%ss" % (bin_label, tag, rc, DONE[bin_label + ":" + tag]["tree"],
                                               DONE[bin_label + ":" + tag]["wall"]), flush=True)


r = subprocess.run(["git", "-C", SHOPR, "stash", "list"], capture_output=True, text=True)
print("stash list:", r.stdout.strip(), flush=True)

# UA: remotes card open, NO input -> chosen row UNFOCUSED: new INACTIVE vs old ACTIVE.
run("old", EXE_OLD, "o-ua", [], 6.0, ["--evidence-action", "vcs.manageRemotes"])
run("new", EXE_NEW, "n-ua", [], 6.0, ["--evidence-action", "vcs.manageRemotes"])

# UB: commit window stashes tab, no row click -> active row unfocused: new INACTIVE vs old ACTIVE.
for lbl, exe, tag in [("old", EXE_OLD, "o-ub"), ("new", EXE_NEW, "n-ub")]:
    run(lbl, exe, tag, [
        {"t": 1.8, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.6},
        {"t": 3.6, "type": "tap", "key": "commit-tab-stashes", "wait_s": 1.8},
    ], 6.6)

# UC: tree menu open, pointer NEVER moves onto a row -> no arm: rows bare in both.
for lbl, exe, tag in [("old", EXE_OLD, "o-uc"), ("new", EXE_NEW, "n-uc")]:
    run(lbl, exe, tag, [
        {"t": 2.2, "type": "tap", "key": "tree-row-1", "wait_s": 1.0},
        {"t": 3.6, "type": "secondary-click", "key": "tree-row-1", "wait_s": 1.2},
    ], 6.0)

with open(os.path.join(OUT, "runs2.json"), "w", encoding="utf-8") as f:
    json.dump({"pids": PIDS, "runs": DONE}, f, indent=1)
print("WAVE2 DONE", flush=True)
