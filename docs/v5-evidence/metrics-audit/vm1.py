# V5 metrics-conformance audit driver (READ-MOSTLY).
# Purpose: dump the shell's rendered geometry/typography over every major surface and
# diff it against the ORACLE built from src/styles/tokens.css + component CSS modules +
# docs/v5-gap-data g-row cites (vm2_digest.py EXPECTS; every constant carries file:line).
# Discipline: fresh GITRUNE_RECENTS_DIR per scenario; Popen + taskkill ONLY our own PIDs;
# user windows (9384 & co.) NEVER touched, no /IM; no git writes to E:\AIProjects\gitrune;
# demo repos = %TEMP%\v5demo\shop-h7 (pristine) + seeded copies shop-m12b (merge lanes) /
# shop-m12s (2 stashes) / shop-m12c (conflict state) from vm1_seed.py.
# One --tree dump per scenario at the final --at (single-profile, lessons 4-12).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("VM_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "vmetrics")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
SHOP = os.path.join(DEMO, "shop-h7")
B = os.path.join(DEMO, "shop-m12b")
S = os.path.join(DEMO, "shop-m12s")
C = os.path.join(DEMO, "shop-m12c")
os.makedirs(OUT, exist_ok=True)
PIDS = []
DONE = {}


def seed(tag, settings=None):
    rec = os.path.join(OUT, "rec-" + tag)
    if os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if settings:
        with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
            f.write(settings)
    return rec


def recent(rec, repo, name):
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": repo.replace("\\", "/"), "name": name,
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, rec, repo, sp, at, extra=None, snap=False):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp]
    if repo:
        argv += ["--open", repo]
    if sp:
        argv += ["--script", sp]
    if snap:
        argv += ["--snap", os.path.join(OUT, tag + ".png")]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    out = open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    t0 = time.time()
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
    out.close()
    err.close()
    ok = os.path.exists(tp)
    DONE[tag] = {"rc": str(rc), "tree": ok, "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, ok, round(time.time() - t0, 1)), flush=True)
    return ok


print("exe mtime:", time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))), flush=True)
ONLY = set(sys.argv[1:])  # optional scenario filter

def want(tag):
    return (not ONLY) or tag in ONLY

# R0 base workbench: frame + project tree + Commit tool window (local tree expanded)
if want("r0"):
    rec = seed("r0")
    sp = script("r0", [{"t": 1.6, "type": "tap", "key": "workbench-frame", "wait_s": 1.0}])
    run("r0", rec, SHOP, sp, 5.5, snap=True)

if want("r0b"):
    rec = seed("r0b")
    sp = script("r0b", [{"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
                        {"t": 4.2, "type": "tap", "key": "tw-commit-tool-expand", "wait_s": 1.6}])
    run("r0b", rec, SHOP, sp, 7.0, snap=True)

# R1 editor tab strip: open two files (dbl click on tree labels)
if want("r1"):
    rec = seed("r1")
    steps = [{"t": 2.0, "type": "double-click", "key": "tree-label-3", "wait_s": 2.6},
             {"t": 5.4, "type": "double-click", "key": "tree-label-5", "wait_s": 2.6}]
    sp = script("r1", steps)
    run("r1", rec, SHOP, sp, 9.2, snap=True)

# R2 log surface on the merge repo: lanes, rows, toolbar, columns, details
if want("r2"):
    rec = seed("r2")
    sp = script("r2", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
                       {"t": 4.2, "type": "tap", "key": "git-tab-log", "wait_s": 3.8},
                       {"t": 9.0, "type": "tap", "key": "log-row-1", "wait_s": 2.2}])
    run("r2", rec, B, sp, 13.0, snap=True)

# R3 diff surface: double-click a Local Changes file -> diff tab
if want("r3"):
    rec = seed("r3")
    sp = script("r3", [{"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
                       {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5}])
    run("r3", rec, SHOP, sp, 10.5, snap=True)

# R4 stash rows (22) on the stash repo
if want("r4s"):
    rec = seed("r4s")
    sp = script("r4s", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
                        {"t": 4.0, "type": "tap", "key": "git-tab-stashes", "wait_s": 3.5}])
    run("r4s", rec, S, sp, 9.0, snap=True)

# R5 console bar (28) + worktrees tree (24) — same process, final state worktrees;
# console probed in its own run for clean rects
if want("r5c"):
    rec = seed("r5c")
    sp = script("r5c", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
                        {"t": 4.0, "type": "tap", "key": "git-tab-console", "wait_s": 3.0},
                        {"t": 7.4, "type": "key", "name": "Escape", "wait_s": 1.0}])
    run("r5c", rec, SHOP, sp, 9.5, snap=True)

if want("r5w"):
    rec = seed("r5w")
    sp = script("r5w", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
                        {"t": 4.0, "type": "tap", "key": "git-tab-worktrees", "wait_s": 3.5}])
    run("r5w", rec, S, sp, 9.0)

# R6 dialogs: new-branch card (vcs.newBranch) / conflicts card 600 / stash dialog 440
if want("r6nb"):
    rec = seed("r6nb")
    sp = script("r6nb", [])
    run("r6nb", rec, SHOP, sp, 4.0, extra=["--evidence-action", "vcs.newBranch"], snap=True)

if want("r6cf"):
    rec = seed("r6cf")
    sp = script("r6cf", [])
    run("r6cf", rec, C, sp, 6.0, extra=["--evidence-action", "vcs.resolveConflicts"], snap=True)

if want("r6st"):
    rec = seed("r6st")
    sp = script("r6st", [])
    run("r6st", rec, S, sp, 5.0, extra=["--evidence-action", "vcs.stash"])

# R7 settings card (open) + Appearance rows after wheel
if want("r7"):
    rec = seed("r7")
    sp = script("r7", [{"t": 2.4, "type": "wheel", "key": "settings-body", "dy": -220, "wait_s": 1.2}])
    run("r7", rec, SHOP, sp, 5.5, extra=["--evidence-action", "file.settings"], snap=True)

# R8 balloons: fetch against a dead remote -> failure balloon (poll chain wakes adoption)
if want("r8"):
    rec = seed("r8")
    steps = [{"t": 2.0, "type": "key", "name": "Escape", "wait_s": 0.5}]
    for i in range(3, 22):
        steps.append({"t": float(i), "type": "key", "name": "Escape", "wait_s": 0.4})
    sp = script("r8", steps)
    run("r8", rec, SHOP, sp, 22.0, extra=["--evidence-action", "vcs.fetch", "--notice-fade-ms", "120000"], snap=True)

# R9 named stripes (pre-seeded global settings, hf8 lane)
if want("r9"):
    rec = seed("r9", settings="[appearance]\nshowToolWindowNames = true\n")
    sp = script("r9", [{"t": 1.6, "type": "tap", "key": "workbench-frame", "wait_s": 1.0}])
    run("r9", rec, SHOP, sp, 5.0, snap=True)

# R10 compact mode (pre-seeded)
if want("r10"):
    rec = seed("r10", settings="[appearance]\ncompactMode = true\n")
    sp = script("r10", [{"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.6}])
    run("r10", rec, SHOP, sp, 6.0, snap=True)

# R11 PR tool window (unavailable gate rows only; gh shim not needed)
if want("r11"):
    rec = seed("r11")
    sp = script("r11", [{"t": 2.0, "type": "key", "name": "Escape", "wait_s": 0.6}] +
                [{"t": float(i), "type": "key", "name": "Escape", "wait_s": 0.4} for i in range(3, 12)])
    run("r11", rec, SHOP, sp, 12.5, extra=["--evidence-action", "github.pullRequests"], snap=True)

with open(os.path.join(OUT, "runs.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": os.path.getmtime(EXE),
               "exe_mtime_str": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
               "pids": PIDS, "runs": DONE}, f, indent=1)
print("ALL DONE", flush=True)
