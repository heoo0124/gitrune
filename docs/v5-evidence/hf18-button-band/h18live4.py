# hf18 round-4: find-bar KEEP via project-tree file open (tree-label double-click = open_editor
# plain doc; the commit-label lane opens a DIFF host which active_meta() refuses).
import json, os, shutil, subprocess, time

OUT = os.path.join(os.environ["TEMP"], "v5h18", "live")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write('[appearance]\ntheme = "dark"\n')
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


steps = [
    {"t": 1.7, "type": "tap", "key": "stripe-button-project", "wait_s": 2.2},
    {"t": 4.3, "type": "double-click", "key": "tree-label-3", "wait_s": 2.6},
    {"t": 7.2, "type": "key", "name": "r", "cmd": True, "wait_s": 1.8},
]
for tag, exe in [("d5d", os.path.join(os.environ["TEMP"], "v5h18", "after.exe")),
                 ("d5db", os.path.join(os.environ["TEMP"], "v5h18", "before.exe"))]:
    rec = seed(tag)
    sp = os.path.join(OUT, tag + ".script.json")
    json.dump(steps, open(sp, "w", encoding="utf-8"), indent=1)
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    argv = [exe, "--size", "1440x900", "--at", "10.0", "--fps", "240",
            "--tree", os.path.join(OUT, tag + ".tree.json"), "--open", SHOP, "--script", sp]
    p = subprocess.Popen(argv, env=env,
                         stdout=open(os.path.join(OUT, tag + ".out.txt"), "w"),
                         stderr=open(os.path.join(OUT, tag + ".err.txt"), "w"))
    rc = p.wait(timeout=180)
    print(tag, "pid", p.pid, "rc", rc, flush=True)
