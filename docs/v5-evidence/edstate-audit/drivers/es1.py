# V5 EDSTATE audit batch 1 - EDITOR text-state lanes, light + dark. FIXED CHAIN (README.md = tree-row-5).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("ES_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "vedit")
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
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, sp, at, extra=None, snap=True, settings=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--open", SHOP]
    if sp:
        argv += ["--script", sp]
    if snap:
        argv += ["--snap", os.path.join(OUT, tag + ".png")]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(tag, settings)
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 180)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "tree": os.path.exists(tp), "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)
    return tp


ONLY = set(sys.argv[1:])
def want(t):
    return (not ONLY) or t in ONLY

DARK = "[appearance]\ntheme = \"dark\"\n"
OPEN = [
    {"t": 2.0, "type": "double-click", "key": "tree-row-5", "wait_s": 1.5},
]

# e1a/e1b: caret blink phase pair (focused editor, caret at line 0).
if want("e1a") or want("e1b"):
    sp = script("e1", OPEN + [{"t": 4.0, "type": "tap", "x": 700.0, "y": 130.0, "wait_s": 1.2}])
    if want("e1a"):
        run("e1a", sp, 7.0)
    if want("e1b"):
        run("e1b", sp, 7.25)

# e2: ACTIVE whole-line selection (shift+Home then shift+Down), editor focused.
if want("e2"):
    sp = script("e2", OPEN + [
        {"t": 4.0, "type": "tap", "x": 700.0, "y": 130.0, "wait_s": 0.8},
        {"t": 5.0, "type": "key", "name": "ArrowDown", "wait_s": 0.4},
        {"t": 5.6, "type": "key", "name": "Home", "shift": True, "wait_s": 0.4},
        {"t": 6.2, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.8},
    ])
    run("e2", sp, 7.5)

# e3: INACTIVE selection: same gesture, window focus dropped (focus:false).
if want("e3"):
    sp = script("e3", OPEN + [
        {"t": 4.0, "type": "tap", "x": 700.0, "y": 130.0, "wait_s": 0.8},
        {"t": 5.0, "type": "key", "name": "ArrowDown", "wait_s": 0.4},
        {"t": 5.6, "type": "key", "name": "Home", "shift": True, "wait_s": 0.4},
        {"t": 6.2, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.6},
        {"t": 6.9, "focus": False},
    ])
    run("e3", sp, 7.8)

# e4: gutter drag -> whole-line selection (x~300 gutter column).
if want("e4"):
    sp = script("e4", OPEN + [
        {"t": 4.0, "type": "down", "x": 300.0, "y": 128.0, "wait_s": 0.1},
        {"t": 4.3, "type": "move", "x": 300.0, "y": 190.0, "wait_s": 0.5},
        {"t": 5.0, "type": "up", "wait_s": 1.0},
    ])
    run("e4", sp, 7.0)

# e5: find bar: Ctrl+F, type "line", Enter -> caret steps onto match.
if want("e5"):
    sp = script("e5", OPEN + [
        {"t": 4.0, "type": "key", "name": "f", "ctrl": True, "wait_s": 1.0},
        {"t": 5.2, "type": "type", "text": "line", "wait_s": 1.0},
        {"t": 6.6, "type": "key", "name": "Enter", "wait_s": 1.2},
    ])
    run("e5", sp, 8.8)

# e7 dark lane: selection + active line + gutter inks.
if want("e7"):
    sp = script("e7", OPEN + [
        {"t": 4.0, "type": "tap", "x": 700.0, "y": 130.0, "wait_s": 0.8},
        {"t": 5.0, "type": "key", "name": "Home", "shift": True, "wait_s": 0.4},
        {"t": 5.6, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 1.6},
    ])
    run("e7", sp, 7.8, settings=DARK)

# e8 dark caret blink pair partner (same chain as e1a, dark).
if want("e8"):
    sp = script("e8", OPEN + [{"t": 4.0, "type": "tap", "x": 700.0, "y": 130.0, "wait_s": 1.2}])
    run("e8", sp, 7.0, settings=DARK)

print(json.dumps(DONE, indent=1))
