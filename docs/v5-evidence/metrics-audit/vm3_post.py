# Post-fix verification: same three scenarios, same driver mechanics, NEW exe,
# output dir %TEMP%\vmetrics-post (pre-fix evidence in %TEMP%\vmetrics stays untouched).
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "vmetrics-post")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    if os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, steps, at, extra=None, timeout=260):
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f)
    tp = os.path.join(OUT, tag + ".tree.json")
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--open", SHOP, "--script", sp] + (extra or [])
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(tag)
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
    err.close()
    print("== %s rc=%s tree=%s" % (tag, rc, os.path.exists(tp)), flush=True)


# tabs: same double-click pair as r1
run("p1", [{"t": 2.0, "type": "double-click", "key": "tree-label-3", "wait_s": 2.6},
           {"t": 5.4, "type": "double-click", "key": "tree-label-5", "wait_s": 2.6}], 9.2)
# balloon: fetch on shop-h7 (origin dead -> failure balloon), Escape poll chain to wake
steps = [{"t": 2.0, "type": "key", "name": "Escape", "wait_s": 0.5}] + \
        [{"t": float(i), "type": "key", "name": "Escape", "wait_s": 0.4} for i in range(3, 22)]
run("p8", steps, 22.0, extra=["--evidence-action", "vcs.fetch", "--notice-fade-ms", "120000"])
# new-branch card
run("p6nb", [], 4.0, extra=["--evidence-action", "vcs.newBranch"])

with open(os.path.join(OUT, "post.json"), "w", encoding="utf-8") as f:
    json.dump({"exe_mtime": os.path.getmtime(EXE),
               "exe_mtime_str": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
               "pids": PIDS}, f, indent=1)


def rect(tag, key):
    t = json.load(open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8-sig"))
    for e in t.get("elements", []):
        if str(e.get("key")) == key and e.get("rect"):
            return [float(x) for x in e["rect"]]
    return None


print("exe", time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(EXE))), flush=True)
t2 = rect("p1", "editor-tab-tab2")
t3 = rect("p1", "editor-tab-tab3")
if t2 and t3:
    print("GAP: inter-tab =", round(t3[0] - (t2[0] + t2[2]), 2), "(pre-fix 6.0, want 2.0)", flush=True)
st = rect("p8", "notif-stack")
if st:
    print("STACK bottom =", round(st[1] + st[3], 2), "(pre-fix 850.0, want 854.0)", flush=True)
nb = rect("p6nb", "new-branch-card")
if nb:
    print("NB width =", nb[2], "(pre-fix 360.0, want 420.0)", flush=True)
print("DONE", flush=True)
