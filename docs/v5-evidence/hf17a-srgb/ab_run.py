# hf17a A/B live runner: same scenarios under before.exe (HEAD a49e6bf) and post-fix exe.
# Own-PIDs only (tracked, taskkill on timeout). NEVER pid 13004 (user window).
# Fresh GITRUNE_RECENTS_DIR per run; demos %TEMP%\v5demo\shop-h7; 1440x900, --snap scale 2.
import json, os, shutil, subprocess, sys, time

A = os.path.join(os.environ["TEMP"], "v5h17a", "ab", sys.argv[1])  # "pre" | "post"
EXE = (os.path.join(os.environ["TEMP"], "v5h17a", "before.exe") if sys.argv[1] == "pre"
       else r"E:\rust-target\debug\gitrune-desktop.exe")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
os.makedirs(A, exist_ok=True)
PIDS = []
DONE = {}

def seed(tag, theme):
    rec = os.path.join(A, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write('[appearance]\ntheme = "%s"\n' % theme)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec

def run(tag, theme, steps, at):
    rec = seed(tag, theme)
    sp = os.path.join(A, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(A, tag + ".tree.json")
    for p in (tp, os.path.join(A, tag + ".png")):
        if os.path.exists(p):
            os.remove(p)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(A, tag + ".png"),
            "--open", SHOP, "--script", sp]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(A, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(A, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "pid": p.pid, "theme": theme, "tree": os.path.exists(tp),
                 "png": os.path.exists(os.path.join(A, tag + ".png")),
                 "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)

LOG_OPEN = [
    {"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
]
# a: focused selection in the log list (tap row-1 => list focus-within => ACTIVE lane),
#    + the git-tab-log active pill (bg-tab-selected) + stripe-button-project (overlay lane).
run("a_dark", "dark", LOG_OPEN + [{"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.4}], 9.0)
run("a_light", "light", LOG_OPEN + [{"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.4}], 9.0)
# b: focus LEAVES the list (project-tree tap) => INACTIVE lane on row-1.
run("b_light", "light", LOG_OPEN + [
    {"t": 7.2, "type": "tap", "key": "log-row-1", "wait_s": 1.0},
    {"t": 8.6, "type": "tap", "key": "tree-row-1", "wait_s": 1.2},
], 10.4)
# c: caption close HOVERED (move, released) => hover red lane.
run("c_light", "light", [{"t": 2.0, "type": "move", "key": "title-bar-close", "wait_s": 1.6}], 4.2)
# d: caption close HELD (down, never released) => press red beats hover.
run("d_light", "light", [{"t": 2.0, "type": "down", "key": "title-bar-close", "wait_s": 1.6}], 4.2)
# e: bare boot (stripe pill + page pixels), dark.
run("e_dark", "dark", [], 3.6)

with open(os.path.join(A, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"variant": sys.argv[1], "exe": EXE,
               "exe_mtime_str": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
               "pids": PIDS, "runs": DONE, "never_pids": [13004]}, f, indent=1)
print("ALL DONE", flush=True)
