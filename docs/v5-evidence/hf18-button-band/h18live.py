# hf18 live A/B driver — button band Option B (dialog footers 24->28, KEEP lanes unchanged).
# Discipline: own PIDs only (user window pid 5852 NEVER touched, no /IM kill); fresh
# GITRUNE_RECENTS_DIR per run; shop-h7 demo; ASCII; 1440x900; --tree dumps only (no PNG needed).
import json, os, shutil, subprocess, time

AFTER = r"%s\v5h18\after.exe" % os.environ["TEMP"]
BEFORE = r"%s\v5h18\before.exe" % os.environ["TEMP"]
OUT = os.path.join(os.environ["TEMP"], "v5h18", "live")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}
SETTINGS_DARK = '[appearance]\ntheme = "dark"\n'
SETTINGS_COMPACT = '[appearance]\ntheme = "dark"\ncompactMode = true\n'


def seed(tag, settings=SETTINGS_DARK):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(settings)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, exe, steps, at, extra=None, settings=SETTINGS_DARK):
    rec = seed(tag, settings)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [exe, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--open", SHOP, "--script", sp] + (extra or [])
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "pid": p.pid, "tree": os.path.exists(tp),
                 "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)


# Commit panel is visible on the git tool window; open it first where needed.
OPEN_GIT = {"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2}
OPEN_COMMIT = {"t": 4.1, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0}

# --- flights (same scripts for before/after) ---------------------------------
# c1: commit panel — commit-button/commit-push-button + toolbar/status regression keys.
run("c1", AFTER, [OPEN_COMMIT], 8.0)
run("c1b", BEFORE, [OPEN_COMMIT], 8.0)

# c2: About dialog via evidence-action (app.about).
run("c2", AFTER, [OPEN_COMMIT], 9.0, extra=["--evidence-action", "app.about"])
run("c2b", BEFORE, [OPEN_COMMIT], 9.0, extra=["--evidence-action", "app.about"])

# c3: New Branch card (vcs.newBranch).
run("c3", AFTER, [OPEN_GIT], 9.0, extra=["--evidence-action", "vcs.newBranch"])
run("c3b", BEFORE, [OPEN_GIT], 9.0, extra=["--evidence-action", "vcs.newBranch"])

# c4: Settings dialog (file.settings) — footer CONVERT + page buttons KEEP.
run("c4", AFTER, [OPEN_GIT,
                  {"t": 6.6, "type": "tap", "key": "settings-tree-vcs", "wait_s": 1.6}],
    10.0, extra=["--evidence-action", "file.settings"])
run("c4b", BEFORE, [OPEN_GIT,
                    {"t": 6.6, "type": "tap", "key": "settings-tree-vcs", "wait_s": 1.6}],
    10.0, extra=["--evidence-action", "file.settings"])

# c5: find bar KEEP lane inside .h(24) strip — commit-label double click opens editor, Ctrl+R.
run("c5", AFTER, [OPEN_COMMIT,
                  {"t": 6.3, "type": "double-click", "key": "commit-label-1", "wait_s": 2.6},
                  {"t": 9.2, "type": "key", "name": "r", "ctrl": True, "wait_s": 1.6}],
    11.5)
run("c5b", BEFORE, [OPEN_COMMIT,
                    {"t": 6.3, "type": "double-click", "key": "commit-label-1", "wait_s": 2.6},
                    {"t": 9.2, "type": "key", "name": "r", "ctrl": True, "wait_s": 1.6}],
    11.5)

# c6: compact arm (B3) — About dialog under compactMode=true.
run("c6", AFTER, [OPEN_COMMIT], 9.0, extra=["--evidence-action", "app.about"],
    settings=SETTINGS_COMPACT)
run("c6b", BEFORE, [OPEN_COMMIT], 9.0, extra=["--evidence-action", "app.about"],
    settings=SETTINGS_COMPACT)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"after": AFTER, "before": BEFORE, "pids": PIDS, "never_pids": [5852],
               "after_sha": "588843774A0A4D006EADFB1B6F32D0FF4F205BD99267B6DB87877071F498EE4C",
               "before_sha": "EF0A718389EDBDC63C42CA5EC08DAE2FD3F19DC54077098FEF5EBCC364FD7A85",
               "runs": DONE}, f, indent=1)
print("ALL DONE", flush=True)
