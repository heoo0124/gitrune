# V5 EDSTATE batch 3 - es-demo repo (multiline dirty app.py): editor caret+selection live lanes,
# diff rows with word pills (unified + split), console out/err/info inks, find bar light.
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("ES_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "vedit")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "es-demo")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}


def seed(tag, settings=None, uni=False):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if settings:
        with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
            f.write(settings)
    if uni:
        with open(os.path.join(rec, "diff-options.json"), "w", encoding="utf-8") as f:
            json.dump({"mode": "unified", "ignore": "none", "highlight": "words",
                       "collapse": True, "syncScroll": True, "alignChanges": False}, f)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "es-demo",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, sp, at, extra=None, snap=True, settings=None, uni=False):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp, "--open", SHOP]
    if sp:
        argv += ["--script", sp]
    if snap:
        argv += ["--snap", os.path.join(OUT, tag + ".png")]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(tag, settings, uni)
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


ONLY = set(sys.argv[1:])
def want(t):
    return (not ONLY) or t in ONLY

DARK = "[appearance]\ntheme = \"dark\"\n"
OPENFILE = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}]

# f1: caret blink pair (app.py, focused, caret line 0 col 1 after tap on first text row)
if want("f1"):
    sp = script("f1", OPENFILE + [
        {"t": 4.0, "type": "tap", "x": 420.0, "y": 92.0, "wait_s": 0.6},
        {"t": 4.8, "type": "key", "name": "Home", "ctrl": True, "wait_s": 0.6},
    ])
    run("f1", sp, 6.0)
if want("f2"):
    sp = script("f2", OPENFILE + [
        {"t": 4.0, "type": "tap", "x": 420.0, "y": 92.0, "wait_s": 0.6},
        {"t": 4.8, "type": "key", "name": "Home", "ctrl": True, "wait_s": 0.6},
    ])
    run("f2", sp, 6.2)

# f3: selection light (shift+Down x3 from line 2) - caret row inside selection
if want("f3"):
    sp = script("f3", OPENFILE + [
        {"t": 4.0, "type": "tap", "x": 420.0, "y": 110.0, "wait_s": 0.6},
        {"t": 4.9, "type": "key", "name": "Home", "shift": True, "wait_s": 0.3},
        {"t": 5.3, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
        {"t": 5.7, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
        {"t": 6.1, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
        {"t": 6.5, "type": "key", "name": "End", "shift": True, "wait_s": 0.8},
    ])
    run("f3", sp, 7.8)

# f4: same gesture, inactive (focus dropped)
if want("f4"):
    sp = script("f4", OPENFILE + [
        {"t": 4.0, "type": "tap", "x": 420.0, "y": 110.0, "wait_s": 0.6},
        {"t": 4.9, "type": "key", "name": "Home", "shift": True, "wait_s": 0.3},
        {"t": 5.3, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
        {"t": 5.7, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
        {"t": 6.5, "focus": False, "wait_s": 0.0},
    ])
    run("f4", sp, 7.4)

# f5: dark selection
if want("f5"):
    sp = script("f5", OPENFILE + [
        {"t": 4.0, "type": "tap", "x": 420.0, "y": 110.0, "wait_s": 0.6},
        {"t": 4.9, "type": "key", "name": "Home", "shift": True, "wait_s": 0.3},
        {"t": 5.3, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
        {"t": 5.7, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 1.4},
    ])
    run("f5", sp, 7.8, settings=DARK)

# f6: unified diff of app.py (word pills + line tints + stripe) light
if want("f6"):
    sp = script("f6", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
        {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
    ])
    run("f6", sp, 10.5, uni=True)

# f7: split diff (default) same file
if want("f7"):
    sp = script("f7", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
        {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
    ])
    run("f7", sp, 10.5)

# f8: console light + out/err lines: fetch action lands cmd/out/err; keep tab open
if want("f8"):
    sp = script("f8", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.0},
        {"t": 4.2, "type": "tap", "key": "git-tab-console", "wait_s": 2.5},
    ])
    run("f8", sp, 9.0, extra=["--evidence-action", "vcs.update"])

# f9: find bar light on app.py (Ctrl+F + query 'value')
if want("f9"):
    sp = script("f9", OPENFILE + [
        {"t": 4.0, "type": "key", "name": "f", "ctrl": True, "wait_s": 1.0},
        {"t": 5.2, "type": "type", "text": "value", "wait_s": 1.4},
    ])
    run("f9", sp, 7.5)

print(json.dumps(DONE, indent=1))
