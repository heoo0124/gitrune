# V5 EDSTATE audit batch 2 - DIFF + CONSOLE lanes, light + dark.
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("ES_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "vedit")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}


def seed(tag, settings=None, diff_mode=None):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if settings:
        with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
            f.write(settings)
    if diff_mode == "unified":
        with open(os.path.join(rec, "diff-options.json"), "w", encoding="utf-8") as f:
            json.dump({"mode": "unified", "ignore": "none", "highlight": "words",
                       "collapse": True, "syncScroll": True, "alignChanges": False}, f)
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
            rc = p.wait(timeout=at * 6 + 240)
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

# d1: unified diff of src/main.rs (hf13 r3 chain: stripe-commit -> dbl commit-label-1).
# Rows: -l0 removed (old line), -l1 added (new line) with word pills; + current-chunk stripe.
if want("d1"):
    sp = script("d1", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
        {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
    ])
    run("d1", sp, 10.5)

# d2: split diff (default mode per hf13 h13split).
if want("d2"):
    sp = script("d2", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
        {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
    ])
    run("d2", sp, 10.5)

# d3: console lane: --evidence-action vcs.fetch logs cmd + out/err lines (no remote -> err).
# Chain: stripe-git -> git-tab-console (tab pill keyed per commit.rs:3417).
if want("d3"):
    sp = script("d3", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.0},
        {"t": 4.2, "type": "tap", "key": "git-tab-console", "wait_s": 1.2},
    ])
    run("d3", sp, 10.5, extra=["--evidence-action", "vcs.fetch"])

# d4: console dark (colors re-parse under Islands Dark).
if want("d4"):
    sp = script("d4", [
        {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.0},
        {"t": 4.2, "type": "tap", "key": "git-tab-console", "wait_s": 1.2},
    ])
    run("d4", sp, 7.5, settings=DARK, extra=["--evidence-action", "vcs.fetch"])

print(json.dumps(DONE, indent=1))
