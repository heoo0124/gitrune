# f_light: the ARCHIVED state-audit "probe" scenario (tap tree-row-1 => selected, move
# tree-row-3 => hover) on BOTH arms — before.exe and post-fix exe — so the tree-hover pixel
# can be compared pre/post for byte-invariance (overlay immunity, S1-PLAN 1.3).
# Own-PID kill only; NEVER pid 13004.
import json, os, shutil, subprocess, time

A = os.path.join(os.environ["TEMP"], "v5h17a", "ab")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
SETTINGS = '[appearance]\ntheme = "light"\n'
STEPS = [
    {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.8},
    {"t": 3.0, "type": "move", "key": "tree-row-3", "wait_s": 0.8},
]
PIDS = []
for variant, exe in (("pre", os.path.join(os.environ["TEMP"], "v5h17a", "before.exe")),
                     ("post", r"E:\rust-target\debug\gitrune-desktop.exe")):
    d = os.path.join(A, variant)
    os.makedirs(d, exist_ok=True)
    rec = os.path.join(d, "rec-f_light")
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(SETTINGS)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    sp = os.path.join(d, "f_light.script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(STEPS, f, indent=1)
    tp = os.path.join(d, "f_light.tree.json")
    for p in (tp, os.path.join(d, "f_light.png")):
        if os.path.exists(p):
            os.remove(p)
    argv = [exe, "--size", "1440x900", "--at", "6.0", "--fps", "240",
            "--tree", tp, "--snap", os.path.join(d, "f_light.png"),
            "--open", SHOP, "--script", sp]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(d, "f_light.out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(d, "f_light.err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        try:
            rc = p.wait(timeout=6 * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    print("== f_light %s rc=%s tree=%s" % (variant, rc, os.path.exists(tp)), flush=True)
print("PIDS", PIDS, flush=True)
