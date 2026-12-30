# Hotfix-20 live spot: .item()-chain menu arming (welcome gear + recent row menu).
# Own-PID taskkill only; NEVER pid 13192. before.exe (23:03:22) vs debug (00:24:35).
import json, os, shutil, subprocess, time

EXE_OLD = os.path.join(os.environ["TEMP"], "v5h20", "before.exe")
EXE_NEW = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h20", "live")
PIDS = []
DONE = {}

LIGHT = '[appearance]\ntheme = "light"\n'


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(LIGHT)
    # Paths DO NOT exist -> maybe_reopen_last stays false -> the run stays on Welcome.
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": "C:/h20-live/alpha", "name": "alpha",
                    "openedAtMs": time.time() * 1000, "branch": "main"},
                   {"path": "C:/h20-live/beta", "name": "beta",
                    "openedAtMs": time.time() * 1000 - 5000, "branch": None}], f)
    return rec


def run(bin_label, exe, tag, steps, at):
    rec = seed(tag)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    for p in (tp, os.path.join(OUT, tag + ".png")):
        if os.path.exists(p):
            os.remove(p)
    argv = [exe, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(OUT, tag + ".png"), "--script", sp]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as o, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as e:
        p = subprocess.Popen(argv, stdout=o, stderr=e, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 120)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[bin_label + ":" + tag] = {"rc": str(rc), "pid": p.pid, "tree": os.path.exists(tp),
                                   "wall": round(time.time() - t0, 1)}
    print("== %s/%s rc=%s tree=%s wall=%ss" % (bin_label, tag, rc, DONE[bin_label + ":" + tag]["tree"],
                                               DONE[bin_label + ":" + tag]["wall"]), flush=True)


# WELCOME GEAR: tap the gear (footer Manage button) -> menu opens -> move onto the
# Keymap Reference row (chain position 3, past the keyed separator) -> armed blue (new only).
GEAR = [
    {"t": 1.8, "type": "tap", "key": "welcome-gear", "wait_s": 1.6},
    {"t": 3.8, "type": "move", "key": "gear-menu-keymap-reference", "wait_s": 1.6},
]
run("old", EXE_OLD, "o-gear", GEAR, 5.8)
run("new", EXE_NEW, "n-gear", GEAR, 5.8)

# GEAR + LEAVE: after arming, move away to the brand -> arm clears, rest fill again (new).
GEAR_LEAVE = GEAR + [{"t": 6.0, "type": "move", "key": "welcome-brand", "wait_s": 1.4}]
run("new", EXE_NEW, "n-gleave", GEAR_LEAVE, 8.0)

# RECENT ROW MENU: tap the row-0 more-button -> menu opens -> move to "Show in Finder"
# (chain position 2) -> armed blue (new); the NEXT row (Move to Group, position 5) stays bare.
REC = [
    {"t": 1.8, "type": "tap", "key": "recent-row-0-menu", "wait_s": 1.6},
    {"t": 3.8, "type": "move", "key": "recent-menu-0-reveal", "wait_s": 1.6},
]
run("old", EXE_OLD, "o-rec", REC, 5.8)
run("new", EXE_NEW, "n-rec", REC, 5.8)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"old": EXE_OLD, "new": EXE_NEW,
               "old_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE_OLD))),
               "new_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE_NEW))),
               "pids": PIDS, "runs": DONE, "never_pids": [13192]}, f, indent=1)
print("ALL DONE", flush=True)
