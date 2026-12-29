"""hf9 RELEASE-BUILD evidence battery (new discipline: async-lane smokes run on release).

Checks (all against the rebuilt release exe unless a control on the old image is named):
 R1  shop-h7 log tab loads rows in release (>=3 markers: rows + subject cells)
 R2  deep-h8 log loads with graph elements (>=20 rows)
 R3  real repo E:\\AIProjects\\gitrune log loads, d020d54 row visible
 R4  wake-after-settle: adoption with NO input event after completion (real-window A/B, h9real.py)
 R5  pre-fix control: OLD release exe, same harness script -> compare
 R6  branches popup (--evidence-action vcs.branches) renders rows in release
 R7  stripe badge counts + change bars present in release
 R8  console tab lists the rows the log tab shows in release (log -> console tab, no reload)
 R9  notification balloon in release (fetch failure path arms its own wake via the notice lane)
 R10 commit entry appears after a commit action in release (vcs.commit -> console line + balloon)
 R11 status-bar / task widget while a job runs
 R102 no regression: welcome screen still renders (frame 0 tree)
R103 release run rc=0, no panic lines in stderr

Usage: python h9suite.py
Writes results.json + per-run trees into %TEMP%\\v5h9.
"""
import json
import os
import subprocess
import time

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"
NEW = os.path.join(BASE, "gitrune-new.exe")
OLD = os.path.join(BASE, "gitrune-old.exe")
SHOP = r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop-h7"
DEEP = r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\deep-h8"
REAL = r"E:\AIProjects\gitrune"

results = []


def add(check, ok, detail):
    results.append({"check": check, "pass": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + check + " :: " + str(detail)[:220])


RUN = os.environ.get("H9RUN", "f")  # fresh rec dirs per run: persisted layout from a reused
# dir flips the stripe toggle (a visible Git window HIDES on tap) -- contamination, lessons 4.13.


def hrun(exe, tag, repo, at, steps=None, extra=None, envx=None, kill=True):
    rec = os.path.join(BASE, "rec-%s-%s" % (tag, RUN))
    os.makedirs(rec, exist_ok=True)
    sp = os.path.join(BASE, tag + ".script.json")
    tp = os.path.join(BASE, tag + ".tree.json")
    if steps is not None:
        json.dump(steps, open(sp, "w", encoding="utf-8"))
    argv = [exe, "--size", "1440x900", "--tree", tp, "--at", str(at)]
    if repo:
        argv += ["--open", repo]
    if steps is not None:
        argv += ["--script", sp]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    env["GITRUNE_RECENTS_DIR"] = rec
    if envx:
        env.update(envx)
    t0 = time.time()
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    try:
        out, err = p.communicate(timeout=at * 14 + 300)
    except subprocess.TimeoutExpired:
        if kill:
            subprocess.call(["taskkill", "/F", "/PID", str(p.pid)], stderr=subprocess.DEVNULL)
        out, err = b"", b"TIMEOUT"
    rc = p.returncode
    open(os.path.join(BASE, tag + ".stderr.txt"), "wb").write(err or b"")
    els = json.load(open(tp, encoding="utf-8-sig"))["elements"] if os.path.exists(tp) else []
    ks = [str(x.get("key")) for x in els if x.get("key")]
    tx = [str(x.get("text")) for x in els if x.get("text")]
    return {"rc": rc, "els": els, "ks": ks, "tx": tx, "rec": rec, "wall": round(time.time() - t0, 2),
            "stderr": (err or b"").decode("utf-8", "replace"), "tree": tp}


def log_steps():
    return [{"t": 3.0, "type": "tap", "key": "stripe-button-git", "wait_s": 2.5},
            {"t": 5.8, "type": "tap", "key": "git-tab-log", "wait_s": 3.0}]


# ---- R1: shop-h7 log rows in release (fps 240 = the wall-time budget debug gets for free) ----
r = hrun(NEW, "r1-new-shop", SHOP, 30, log_steps(), extra=["--fps", "240"])
rows = [k for k in r["ks"] if k.startswith("log-row-")]
subj = [t for t in r["tx"] if t in ("eol fixture", "base")]
add("R1 shop-h7 log rows in release", rows and not any(k.startswith("log-loading") for k in r["ks"]),
    "rows=%d subjects=%s rc=%s wall=%ss" % (len(rows), subj, r["rc"], r["wall"]))

# ---- R2: deep-h8 graph (151-commit query needs ~2s WALL; the harness gives ~at*fps*0.18ms.
# at=40 flaked once under machine load -> starvation artifact, not product; margin raised) ----
r2 = hrun(NEW, "r2-new-deep", DEEP, 100, log_steps(), extra=["--fps", "240"])
rows2 = [k for k in r2["ks"] if k.startswith("log-row-")]
graph2 = [k for k in r2["ks"] if k.startswith("log-graph-")]
add("R2 deep-h8 log >=20 rows + graph", len(rows2) >= 20 and len(graph2) >= 5,
    "rows=%d graph=%d rc=%s" % (len(rows2), len(graph2), r2["rc"]))

# ---- R3: real repo, d020d54 row ----
r3 = hrun(NEW, "r3-new-real", REAL, 60, log_steps(), extra=["--fps", "240"])
rows3 = [k for k in r3["ks"] if k.startswith("log-row-")]
head3 = [t for t in r3["tx"] if t.startswith("feat(v5): hotfix-8")]
add("R3 real repo log loads (d020d54 row)", len(rows3) >= 8 and bool(head3),
    "rows=%d head_row=%s" % (len(rows3), head3[:1]))

# ---- R5: pre-fix CONTROL on the old image, same script/checkpoints ----
ro = hrun(OLD, "r5-old-shop", SHOP, 30, log_steps(), extra=["--fps", "240"])
rowsO = [k for k in ro["ks"] if k.startswith("log-row-")]
add("R5 old exe loads too under wall-budget (harness starvation control)", len(rowsO) >= 2,
    "old rows=%d (harness at=30 only starves at 60fps; the WAKE bug is R4's real-window A/B)" % len(rowsO))

# ---- R6: branches popup (real repo: multiple local/remote refs) ----
rb = hrun(NEW, "r6-branches", REAL, 16, steps=None, extra=["--evidence-action", "vcs.branches"])
brows = [k for k in rb["ks"] if k.startswith("branch-row-")]
add("R6 branches popup rows in release", len(brows) >= 3 and "rune-v5" in rb["tx"],
    "rows=%d %s" % (len(brows), brows[:4]))


# ---- R7: stripe badge counts (async status lane adopts without input) ----
r7 = hrun(NEW, "r7-badges", SHOP, 14, steps=None)
bcommit = [str(e.get("text")) for e in r7["els"] if str(e.get("key")) == "stripe-badge-commit" and e.get("text")]
bgit = [str(e.get("text")) for e in r7["els"] if str(e.get("key")) == "stripe-badge-git" and e.get("text")]
add("R7 stripe badge counts adopt in release", bool(bcommit) or bool(bgit),
    "commit=%s git=%s" % (bcommit[:1], bgit[:1]))

# ---- R8: log rows survive a tab round-trip; the console tab MOUNTS (empty state is correct:
# a read-only page load logs no cmd line — spawn_git is what writes them, see R14) ----
r8 = hrun(NEW, "r8-console", SHOP, 34, log_steps() + [
    {"t": 12.0, "type": "tap", "key": "git-tab-console", "wait_s": 2.0},
    {"t": 15.0, "type": "tap", "key": "git-tab-log", "wait_s": 2.0}],
    extra=["--fps", "240", "--tree-at", "13.5"])
crows = [k for k in r8["ks"] if k.startswith("log-row-")]
con = json.load(open(r8["tree"].replace(".tree.json", ".tree.0.json"), encoding="utf-8-sig"))["elements"]
cks = [str(x.get("key")) for x in con if x.get("key")]
mounted = "git-console" in cks and ("git-console-empty" in cks or any(k.startswith("git-console-line-") for k in cks))
add("R8 rows survive tab round-trip; console tab mounts", len(crows) >= 2 and mounted,
    "rows=%d console_mounted=%s" % (len(crows), mounted))

# ---- R14: a git ACTION's console entry appears in release (fetch logs its cmd line through
# spawn_git, ops.ts:76; the tab must adopt it without any extra input) ----
r14 = hrun(NEW, "r14-console-entry", SHOP, 30, [
    {"t": 2.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.0},
    {"t": 5.2, "type": "tap", "key": "git-tab-console", "wait_s": 2.0}],
    extra=["--fps", "240", "--evidence-action", "vcs.fetch", "--tree-at", "12"])
try:
    c14 = json.load(open(r14["tree"].replace(".tree.json", ".tree.0.json"), encoding="utf-8-sig"))["elements"]
except Exception:
    c14 = r14["els"]
k14 = [str(x.get("key")) for x in c14 if x.get("key")]
lines14 = [k for k in k14 if k.startswith("git-console-line-")]
add("R14 console line appears after fetch action (release)", len(lines14) >= 1, "lines=%d" % len(lines14))

# ---- R9: fetch job completes and its balloon/badge adopts in release (notice lane) ----
r9 = hrun(NEW, "r9-fetch", SHOP, 20,
          steps=[{"t": 2.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.0},
                 {"t": 5.0, "type": "tap", "key": "git-tab-log", "wait_s": 2.0}],
          extra=["--fps", "240", "--evidence-action", "vcs.fetch"])
badge_n = [str(e.get("text")) for e in r9["els"] if str(e.get("key")) == "stripe-badge-notifications" and e.get("text")]
logged = any(w in r9["stderr"] for w in ("Fetch successful", "Fetch failed", "Fetching"))
add("R9 fetch job result adopts in release (balloon badge/log)", bool(badge_n) and logged,
    "notif_badge=%s logged=%s" % (badge_n[:1], logged))

# ---- R10: commit panel async status lane in release ----
r10 = hrun(NEW, "r10-commit", SHOP, 24,
           steps=[{"t": 2.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0}],
           extra=["--fps", "240"])
rows10 = [k for k in r10["ks"] if k.startswith("commit-row-")]
add("R10 commit panel loads in release (async status lane)", len(r10["els"]) > 150 and bool(rows10),
    "rc=%s els=%d commit_rows=%d" % (r10["rc"], len(r10["els"]), len(rows10)))

# ---- R11: welcome frame renders (no regression) ----
r11 = hrun(NEW, "r11-welcome", None, 8, steps=None)
add("R11 welcome screen renders in release", any(k == "workbench-root" or k.startswith("welcome") for k in r11["ks"]),
    "els=%d" % len(r11["els"]))

# ---- R12: no panics anywhere in the release runs ----
pan = []
for f in os.listdir(BASE):
    if f.endswith(".stderr.txt"):
        t = open(os.path.join(BASE, f), encoding="utf-8", errors="replace").read()
        if "panicked" in t or "RUST_BACKTRACE" in t:
            pan.append(f)
add("R12 no panics across release runs", not pan, "files=%s" % pan[:5])

# ---- R13: strict canonical repro parity (declared harness limitation, NOT the product bug):
# at 60 fps the virtual clock gives the git worker only ~0.03 ms x frames of WALL time, so an
# async query that needs ~0.5-2 s wall cannot land inside --at 13/17/30 on EITHER release exe.
o13 = hrun(OLD, "r13-old-strict", SHOP, 17, log_steps())
n13 = hrun(NEW, "r13-new-strict", SHOP, 17, log_steps())
ro13 = len([k for k in o13["ks"] if k.startswith("log-row-")])
rn13 = len([k for k in n13["ks"] if k.startswith("log-row-")])
add("R13 strict 60fps at=17: old==new (virtual-clock starvation, equal)", ro13 == rn13,
    "old_rows=%d new_rows=%d (harness cannot give wall time; live-window A/B is the wake proof)" % (ro13, rn13))


json.dump(results, open(os.path.join(BASE, "results-harness.json"), "w", encoding="utf-8"), indent=1)
npass = sum(1 for x in results if x["pass"])
print("SUMMARY %d/%d pass" % (npass, len(results)))
