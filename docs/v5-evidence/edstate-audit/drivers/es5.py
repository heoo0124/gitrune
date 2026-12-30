# V5 EDSTATE batch 5 - dark split diff (d5), console ERR lane live (d6: es-demo has no remote
# -> fetch logs err), find-bar painted with editor focus (d7). Post-fix exe.
import json, os, shutil, subprocess, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "vedit")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}
DARK = "[appearance]\ntheme = \"dark\"\n"


def seed(tag, repo, settings=None):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if settings:
        with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
            f.write(settings)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": repo.replace("\\", "/"), "name": os.path.basename(repo),
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, repo, sp, at, settings=None, extra=None, uni=False):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    steps = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}] if sp == "editor" else sp
    spath = None
    if steps:
        spath = os.path.join(OUT, tag + ".script.json")
        with open(spath, "w", encoding="utf-8") as f:
            json.dump(steps, f, indent=1)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp, "--snap",
            os.path.join(OUT, tag + ".png"), "--open", repo]
    if spath:
        argv += ["--script", spath]
    argv += extra or []
    rec = seed(tag, repo, settings)
    if uni:
        with open(os.path.join(rec, "diff-options.json"), "w", encoding="utf-8") as f:
            json.dump({"mode": "unified", "ignore": "none", "highlight": "words",
                       "collapse": True, "syncScroll": True, "alignChanges": False}, f)
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 240)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "tree": os.path.exists(tp), "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)


SHOP = os.path.join(DEMO, "shop-h7")
ES = os.path.join(DEMO, "es-demo")

# d5: dark SPLIT diff of es-demo app.py (divider --bg-app #191a1c + border #26282c; word pills dark)
DIFFCHAIN = [
    {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
    {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
]
run("d5", ES, DIFFCHAIN, 10.5, settings=DARK)

# d6: console err lane (es-demo has NO remote -> fetch fails -> err line)
CONCHAIN = [
    {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.0},
    {"t": 4.2, "type": "tap", "key": "git-tab-console", "wait_s": 2.5},
]
run("d6", ES, CONCHAIN, 10.0, extra=["--evidence-action", "vcs.fetch"])

# d7: find bar with the editor focused: open app.py, tap text, Ctrl+F, type 'total'
run("d7", ES, "editor", 4.6)
FINDCHAIN = [
    {"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5},
    {"t": 4.0, "type": "tap", "key": "code-editor", "wait_s": 0.6},
    {"t": 4.8, "type": "key", "name": "f", "ctrl": True, "wait_s": 1.0},
    {"t": 6.0, "type": "type", "text": "total", "wait_s": 1.6},
]
spath = os.path.join(OUT, "d7b.script.json")
with open(spath, "w", encoding="utf-8") as f:
    json.dump(FINDCHAIN, f, indent=1)
rec = seed("d7b", ES)
tp = os.path.join(OUT, "d7b.tree.json")
argv = [EXE, "--size", "1440x900", "--at", "8.6", "--fps", "240", "--tree", tp, "--snap",
        os.path.join(OUT, "d7b.png"), "--open", ES, "--script", spath]
env = dict(os.environ)
env["GITRUNE_RECENTS_DIR"] = rec
with open(os.path.join(OUT, "d7b.out.txt"), "w") as out, open(os.path.join(OUT, "d7b.err.txt"), "w") as err:
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=140)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
DONE["d7b"] = {"rc": str(rc), "tree": os.path.exists(tp)}
print("== d7b rc=%s tree=%s" % (rc, os.path.exists(tp)), flush=True)
print(json.dumps(DONE, indent=1))
