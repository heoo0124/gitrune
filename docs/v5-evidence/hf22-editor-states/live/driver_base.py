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
