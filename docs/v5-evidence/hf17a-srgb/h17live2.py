# hf17a: re-run the acceptance captures that need fixing (lc hover lane as original, lg menu)
# plus parity with the archived h16 suite's 7 runs. Own-PID kill only; NEVER pid 13004.
import json, os, shutil, subprocess, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17a", "h16live")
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


LOG_OPEN = [
    {"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
]
# lc = the ORIGINAL archived steps: hover row-1 (unselected after the auto-select of row-0).
run("lc", LOG_OPEN + [{"t": 7.2, "type": "move", "key": "log-row-1", "wait_s": 1.4}], 9.0)
# lg = context menu over a focused selection (#5 deferral lane, parity with the archived suite).
run("lg", LOG_OPEN + [{"t": 7.2, "type": "secondary-click", "key": "log-row-1", "wait_s": 1.2}], 9.0)

old = json.load(open(os.path.join(OUT, "runs.json"), encoding="utf-8"))
old["runs"].update(DONE)
old["pids"] = old.get("pids", []) + PIDS
old["lc_lg_note"] = "lc/lg re-run pass 2 (lc pass 1 used a nonexistent log-row-2 key; steps now match the archived h16live.py)"
json.dump(old, open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8"), indent=1)
print("ALL DONE", flush=True)
