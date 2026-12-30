# Wave 3: remotes dialog CLICK lane (fixture now has 2 remotes).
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


# TH: click remotes-row-upstream (select it) -> row focused: new = ACTIVE (focus lane fired),
# and the click lane works in BOTH binaries (regression). Dump proves focus-within WRITE.
for lbl, exe, tag in [("old", EXE_OLD, "o-th"), ("new", EXE_NEW, "n-th")]:
    run(lbl, exe, tag, [
        {"t": 2.6, "type": "tap", "key": "remotes-row-upstream", "wait_s": 1.6},
    ], 6.2, ["--evidence-action", "vcs.manageRemotes"])

with open(os.path.join(OUT, "runs3.json"), "w", encoding="utf-8") as f:
    json.dump({"pids": PIDS, "runs": DONE}, f, indent=1)
print("WAVE3 DONE", flush=True)
