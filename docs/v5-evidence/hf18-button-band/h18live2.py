# hf18 round-2: fixed dialogs A/B (evidence actions fire at first poll; NO taps after, or the
# scrim backdrop closes them). Chords use cmd:true (hf6 lesson). Settings KEEP page = proxy
# (visible tree row), find bar via Ctrl+R chord cmd:true. Own PIDs; user pid 5852 never touched.
import json, os, shutil, subprocess, time

AFTER = r"%s\v5h18\after.exe" % os.environ["TEMP"]
BEFORE = r"%s\v5h18\before.exe" % os.environ["TEMP"]
OUT = os.path.join(os.environ["TEMP"], "v5h18", "live")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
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


MARK = [{"t": 3.0, "type": "mark", "name": "end"}]

# d2/d2b: About dialog only (no taps — scrim backdrop would eat them).
run("d2", AFTER, MARK, 4.5, extra=["--evidence-action", "app.about"])
run("d2b", BEFORE, MARK, 4.5, extra=["--evidence-action", "app.about"])

# d4/d4b: Settings dialog + proxy page (footer CONVERT + page-button KEEP visible).
S4 = [{"t": 2.4, "type": "tap", "key": "settings-tree-general.httpProxy", "wait_s": 1.6},
      {"t": 5.4, "type": "mark", "name": "end"}]
run("d4", AFTER, S4, 6.8, extra=["--evidence-action", "file.settings"])
run("d4b", BEFORE, S4, 6.8, extra=["--evidence-action", "file.settings"])

# d5/d5b: find bar KEEP lane (commit panel -> double-click file -> cmd+R replace bar).
S5 = [{"t": 1.7, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.2},
      {"t": 4.6, "type": "double-click", "key": "commit-label-1", "wait_s": 2.6},
      {"t": 7.6, "type": "key", "name": "r", "cmd": True, "wait_s": 1.8}]
run("d5", AFTER, S5, 10.0)
run("d5b", BEFORE, S5, 10.0)

# d6/d6b: compact arm (B3): about dialog under compactMode=true.
run("d6", AFTER, MARK, 4.5, extra=["--evidence-action", "app.about"], settings=SETTINGS_COMPACT)
run("d6b", BEFORE, MARK, 4.5, extra=["--evidence-action", "app.about"], settings=SETTINGS_COMPACT)

# d7/d7b: stash dialog (dialog_card family) — evidence action vcs.shelf? use stash via toolwindow:
# simpler lane: rollback dialog is not idle-openable; instead the PULL dialog via evidence-action.
run("d7", AFTER, MARK, 4.5, extra=["--evidence-action", "vcs.pull"])
run("d7b", BEFORE, MARK, 4.5, extra=["--evidence-action", "vcs.pull"])

with open(os.path.join(OUT, "runs2.json"), "w", encoding="utf-8") as f:
    json.dump({"pids": PIDS, "never_pids": [5852], "runs": DONE}, f, indent=1)
print("ALL DONE", flush=True)
