# hf22 live A/B: #13 pane-inactive selection stand-in + #10 find-match painting.
# Runs each scenario on BOTH exes (before.exe vs the fresh debug exe) against es-demo.
import json, os, shutil, subprocess, sys, time

OUT = os.path.join(os.environ["TEMP"], "v5h22")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "es-demo")
EXES = {
    "pre": os.path.join(OUT, "before.exe"),
    "post": r"E:\rust-target\debug\gitrune-desktop.exe",
}
PIDS = []
DONE = {}


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "es-demo",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(side, tag, sp, at, settings=None, extra=None, snap=True):
    stem = side + "-" + tag
    tp = os.path.join(OUT, stem + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXES[side], "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--open", SHOP]
    if sp:
        argv += ["--script", sp]
    if snap:
        argv += ["--snap", os.path.join(OUT, stem + ".png")]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(stem)
    if settings:
        with open(os.path.join(env["GITRUNE_RECENTS_DIR"], "settings.toml"), "w",
                  newline="\n", encoding="utf-8") as f:
            f.write(settings)
    with open(os.path.join(OUT, stem + ".out.txt"), "w", encoding="utf-8") as o, \
         open(os.path.join(OUT, stem + ".err.txt"), "w", encoding="utf-8") as e:
        p = subprocess.Popen(argv, stdout=o, stderr=e, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 240)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[stem] = {"rc": str(rc), "tree": os.path.exists(tp), "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (stem, rc, DONE[stem]["tree"], DONE[stem]["wall"]), flush=True)


DARK = "[appearance]\ntheme = \"dark\"\n"
OPENFILE = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}]

# a2: PANE-INACTIVE selection light — select, then tap a tree row (focus leaves the editor).
SEL = OPENFILE + [
    {"t": 4.0, "type": "tap", "x": 420.0, "y": 110.0, "wait_s": 0.6},
    {"t": 4.9, "type": "key", "name": "Home", "shift": True, "wait_s": 0.3},
    {"t": 5.3, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
    {"t": 5.7, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
    {"t": 6.1, "type": "key", "name": "End", "shift": True, "wait_s": 0.6},
]
for side in ("pre", "post"):
    sp = script("a2-" + side, SEL + [{"t": 6.9, "type": "tap", "key": "tree-row-0", "wait_s": 1.2}])
    run(side, "a2", sp, 8.6)
    sp = script("a3-" + side, SEL + [{"t": 6.9, "type": "tap", "key": "tree-row-0", "wait_s": 1.2}])
    run(side, "a3", sp, 8.6, settings=DARK)
    # a1: focused regression guard (live active quad on both exes)
    sp = script("a1-" + side, SEL)
    run(side, "a1", sp, 7.4)

# b1/b2: find "value" + step — matches painted light + dark.
FIND = OPENFILE + [
    {"t": 4.0, "type": "key", "name": "f", "ctrl": True, "wait_s": 1.0},
    {"t": 5.2, "type": "type", "text": "value", "wait_s": 1.2},
    {"t": 6.6, "type": "key", "name": "Enter", "wait_s": 1.4},
]
for side in ("pre", "post"):
    sp = script("b1-" + side, FIND)
    run(side, "b1", sp, 8.6)
    sp = script("b2-" + side, FIND)
    run(side, "b2", sp, 8.6, settings=DARK)

with open(os.path.join(OUT, "live-run.json"), "w", encoding="utf-8") as f:
    json.dump(DONE, f, indent=1)
print(json.dumps(DONE, indent=1))
