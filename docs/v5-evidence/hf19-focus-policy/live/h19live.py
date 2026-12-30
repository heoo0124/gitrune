# Hotfix-19 live A/B (READ-MOSTLY). Own-PID taskkill only; NEVER pid 20596.
# before.exe (20:14:40) vs debug (23:03:22); light theme pinned except tg (dark).
import json, os, shutil, subprocess, sys, time

EXE_OLD = os.path.join(os.environ["TEMP"], "v5h19", "before.exe")
EXE_NEW = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h19", "live")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
SHOPR = os.path.join(OUT, "shop-rem")
PIDS = []
DONE = {}

LIGHT = '[appearance]\ntheme = "light"\n'
DARK = '[appearance]\ntheme = "dark"\n'


def rem_fixture():
    if os.path.exists(SHOPR):
        shutil.rmtree(SHOPR, ignore_errors=True)
    shutil.copytree(SHOP, SHOPR)
    subprocess.run(["git", "-C", SHOPR, "remote", "add", "origin", "https://example.invalid/shop-rem.git"],
                   capture_output=True)
    subprocess.run(["git", "-C", SHOPR, "remote", "add", "upstream", "https://example.invalid/upstream.git"],
                   capture_output=True)


def seed(tag, theme, shop):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(theme)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": shop.replace("\\", "/"), "name": os.path.basename(shop),
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run_A_B(tag, steps, at, extra=None, theme=None, shop=None):
    run("old", EXE_OLD, "o-" + tag, steps, at, extra, theme, shop)
    run("new", EXE_NEW, "n-" + tag, steps, at, extra, theme, shop)


def run(bin_label, exe, tag, steps, at, extra=None, theme=None, shop=None):
    rec = seed(tag, theme or LIGHT, shop or SHOP)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    for p in (tp, os.path.join(OUT, tag + ".png")):
        if os.path.exists(p):
            os.remove(p)
    argv = [exe, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(OUT, tag + ".png"),
            "--open", shop or SHOP, "--script", sp] + (extra or [])
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as out, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as err:
        p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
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


LOG_OPEN = [
    {"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 2.6},
]

# TA: tree click focuses the host -> selection ACTIVE (both binaries: lane present).
run_A_B("ta", [{"t": 2.2, "type": "tap", "key": "tree-row-1", "wait_s": 1.4}], 6.0)

# TB: tree click, then LOG row click steals focus -> tree selection falls to INACTIVE
# (new) vs stays ACTIVE (old = pre-fix always-active bug). Also the hf16 log lane
# unchanged: focused log row = active in both.
run_A_B("tb", LOG_OPEN + [
    {"t": 7.4, "type": "tap", "key": "tree-row-1", "wait_s": 1.2},
    {"t": 9.0, "type": "tap", "key": "log-row-1", "wait_s": 1.4},
], 11.6)

# TC: tree context menu + pointer move arm -> armed row paints pinned selection blue (new);
# old rows never enter a selected lane (rest fill stays bare; kit hover was grey overlay).
run_A_B("tc", [
    {"t": 2.2, "type": "tap", "key": "tree-row-1", "wait_s": 1.0},
    {"t": 3.6, "type": "secondary-click", "key": "tree-row-1", "wait_s": 1.2},
    {"t": 5.2, "type": "move", "key": "tree-menu-cut", "wait_s": 1.4},
], 7.6)

# TD: hover the OPEN stripe button (project) + baseline (no hover) -> new shows the
# selected lane under the pointer (overlay suppressed); old tints it further.
run_A_B("td", [{"t": 2.4, "type": "move", "key": "stripe-button-project", "wait_s": 1.6}], 6.0)
run_A_B("te", [], 4.2)

# TG (dark): the filter chip toggle repricing lane (active_fill = --bg-toolbar-selected
# #2e4d89 vs old kit pressed = bg_selected #2a4371; Button.module.css:101-102).
run_A_B("tg", LOG_OPEN + [{"t": 7.2, "type": "tap", "key": "log-toggle-regex", "wait_s": 1.4}],
        9.6, theme=DARK)

# TH: remotes dialog (fixture w/ 2 remotes, card opened via evidence action):
# unfocused chosen row = INACTIVE (new) vs ACTIVE (old); a click focuses -> active in both.
run_A_B("th", [
    {"t": 2.4, "type": "tap", "key": "remotes-row-origin", "wait_s": 1.4},
], 6.0, extra=["--evidence-action", "vcs.manageRemotes"], shop=SHOPR)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"old": EXE_OLD, "new": EXE_NEW,
               "old_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE_OLD))),
               "new_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE_NEW))),
               "pids": PIDS, "runs": DONE, "never_pids": [20596]}, f, indent=1)
print("ALL DONE", flush=True)
