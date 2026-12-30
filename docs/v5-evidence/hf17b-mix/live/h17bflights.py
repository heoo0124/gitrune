# hf17b live A/B flights v2: before.exe vs after.exe, dark+light.
# OWN PIDs only. NEVER pid 4632 (user window). Fresh GITRUNE_RECENTS_DIR per run.
import json, os, shutil, subprocess, time, sys

T = os.environ["TEMP"]
OUT = os.path.join(T, "v5h17b", "live")
SHOP = os.path.join(T, "v5demo", "shop-h7")
EXES = {
    "pre": os.path.join(T, "v5h17b", "before.exe"),
    "post": os.path.join(T, "v5h17b", "after.exe"),
}
PIDS = []
NEVER = [4632]
os.makedirs(OUT, exist_ok=True)

def run(tag, exe_key, theme, steps, at, open_repo):
    exe = EXES[exe_key]
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write('[appearance]\ntheme = "%s"\n' % theme)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    for p in (tp, pp):
        if os.path.exists(p):
            os.remove(p)
    argv = [exe, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", pp, "--script", sp]
    if open_repo:
        argv += ["--open", SHOP]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    print("== %s exe=%s rc=%s tree=%s png=%s wall=%ss" % (
        tag, exe_key, rc, os.path.exists(tp), os.path.exists(pp), round(time.time() - t0, 1)), flush=True)
    return {"rc": str(rc), "pid": p.pid}

BRANCH_SCRIPT = [{"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
                 {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
                 {"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.6},
                 {"t": 9.6, "type": "tap", "key": "log-tool-new-branch", "wait_s": 2.2}]
LOG_SCRIPT = [{"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
              {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
              {"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.6}]
COMMIT_SCRIPT = [{"t": 1.8, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.6},
                 {"t": 3.9, "type": "move", "key": "commit-button", "wait_s": 1.6}]

only = sys.argv[1:] if len(sys.argv) > 1 else None
plan = []
for side in ("post", "pre"):
    for sfx, theme in (("d", "dark"), ("l", "light")):
        plan.append(("branch-%s-%s" % (sfx, side), side, theme, BRANCH_SCRIPT, 12.6, True))
        plan.append(("log-%s-%s" % (sfx, side), side, theme, LOG_SCRIPT, 9.4, True))
    plan.append(("commit-d-%s" % side, side, "dark", COMMIT_SCRIPT, 6.2, True))

res = {}
for tag, side, theme, steps, at, op in plan:
    if only and tag not in only:
        continue
    res[tag] = run(tag, side, theme, steps, at, op)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"exes": {k: {"path": v, "mtime": os.path.getmtime(v)} for k, v in EXES.items()},
               "pids": PIDS, "never_pids": NEVER, "runs": res}, f, indent=1)
print("ALL DONE", flush=True)
