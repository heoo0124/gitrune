# hf17b suite-rerun orchestration (SEQUENTIAL — one desktop process at a time).
# 1) abf f_light both arms (before.exe vs after.exe) — overlay-identity pixel lane (feeds 2)
# 2) stateaudit identity chain on the 17b build (sa_verdict reads the abf pixels)
# 3) h16 la..lg flights + updated results (identity, tint repriced)
# Own PIDs only; NEVER pid 4632.
import os, subprocess, sys, time, json, shutil

T = os.environ["TEMP"]
H = os.path.join(T, "v5h17b")


def sh(name, cwd=None, log=None, timeout=1800):
    t0 = time.time()
    lg = open(log, "a", encoding="utf-8") if log else sys.stdout
    lg.write("== %s start %s\n" % (name, time.strftime("%H:%M:%S")))
    lg.flush()
    rc = subprocess.run([sys.executable, name], cwd=cwd, stdout=lg, stderr=lg, timeout=timeout).returncode
    lg.write("== %s rc=%s wall=%.0fs\n" % (name, rc, time.time() - t0))
    lg.flush()
    if log:
        lg.close()
    print("%s rc=%s" % (name, rc), flush=True)
    return rc


# ---- 1) abf f_light arms
AB = os.path.join(H, "abf")
os.makedirs(os.path.join(AB, "pre"), exist_ok=True)
os.makedirs(os.path.join(AB, "post"), exist_ok=True)
SHOP = os.path.join(T, "v5demo", "shop-h7")
SETTINGS = '[appearance]\ntheme = "light"\n'
STEPS = [
    {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.8},
    {"t": 3.0, "type": "move", "key": "tree-row-3", "wait_s": 0.8},
]
for variant, exe in (("pre", os.path.join(H, "before.exe")),
                     ("post", r"E:\rust-target\debug\gitrune-desktop.exe")):
    d = os.path.join(AB, variant)
    rec = os.path.join(d, "rec-f_light")
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n") as f:
        f.write(SETTINGS)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    sp = os.path.join(d, "f_light.script.json")
    json.dump(STEPS, open(sp, "w"))
    tp = os.path.join(d, "f_light.tree.json")
    for p in (tp, os.path.join(d, "f_light.png")):
        if os.path.exists(p):
            os.remove(p)
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(d, "f_light.out.txt"), "w") as out, open(os.path.join(d, "f_light.err.txt"), "w") as err:
        p = subprocess.Popen([exe, "--size", "1440x900", "--at", "6.0", "--fps", "240",
                              "--tree", tp, "--snap", os.path.join(d, "f_light.png"),
                              "--open", SHOP, "--script", sp], stdout=out, stderr=err, env=env)
        try:
            rc = p.wait(timeout=6 * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    print("== f_light %s rc=%s tree=%s" % (variant, rc, os.path.exists(tp)), flush=True)

# ---- 2) stateaudit chain
SA = os.path.join(H, "stateaudit")
LOG = os.path.join(SA, "chain17b.log")
open(LOG, "w").close()
for n in ("probe.py", "vs1.py", "vs2.py", "vs3.py", "vs4.py", "post.py",
          "digest_id.py", "pixels_id.py", "postcheck_id.py", "sa_verdict.py"):
    sh(os.path.join(SA, n), cwd=SA, log=LOG)

# ---- 3) h16 la..lg + results
sh(os.path.join(H, "h17blive.py"), cwd=H)
sh(os.path.join(H, "h17bh16results.py"), cwd=H)

print("SUITE ORCHESTRATION DONE", flush=True)
