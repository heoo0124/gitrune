# hf24 step-7 (v2): post-swap release sanity on the NEW canonical release exe.
# Lives OUTSIDE OUT (v1 wiped itself via rmtree). Driver pattern = worker's PROVEN
# %TEMP%\v5h24\driver.py + j_lib.py reset_layout discipline. Own PIDs only;
# NEVER touches pid 20748 (already killed by the swap) nor any window we don't own.
#
# Checks:
#   S0 mirror identity (mtime/bytes/--version)
#   S1 long file opened + internal viewport node exists on the release mirror
#   S2 wheel: far-band PNG hash CHANGES (idle -> hold)
#   S3 editor vertical bar node opacity > 0 DURING the wheel hold
#   S4 editor vertical bar mounted with opacity == 0 at rest (no phantom visible bar;
#      same criterion as unit C-5 / live L9 -- overlay bars fade to 0, nodes persist)
#   S5 PageDown band shift (p1 != w1)
#   S6 regression: git-tab pill #e3ebfe (LIGHT boot) on the new release mirror (hf17a lane)
import json, os, shutil, subprocess, sys, time, hashlib
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h24rel")
if os.path.isdir(OUT):
    for f in os.listdir(OUT):
        if f.startswith(("s0-", "s1-", "s2-", "g1-", "rec-", "results-")):
            p = os.path.join(OUT, f)
            shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)
os.makedirs(OUT, exist_ok=True)
EXE = r"E:\rust-target\release\gitrune-desktop.exe"
FIX = os.path.join(OUT, "fixture")
REPO = os.path.join(OUT, "repo")
BAND = (340, 700, 1370, 820)
PIDS = []
CHECKS = []
NEVER = [20748]
VPBAR = "/code-editor/scroll-scroll-area/scroll-bar"


def check(cid, ok, detail):
    CHECKS.append({"id": cid, "pass": bool(ok), "detail": detail})
    print("%s %s : %s" % ("PASS" if ok else "FAIL", cid, detail), flush=True)


def make_fixture_repo():
    global REPO
    shutil.rmtree(FIX, ignore_errors=True)
    os.makedirs(FIX)
    with open(os.path.join(FIX, "many.py"), "w", encoding="utf-8") as f:
        for i in range(240):
            f.write("def probe_%03d(value):\n    return value * %d  # marker line %d\n" % (i, i, i))
    # worker driver.py lesson: a previous arm can briefly lock .git objects; fall back
    # to a fresh timestamped clone dir instead of fighting the lock.
    cand = REPO
    for attempt in range(8):
        if not os.path.exists(cand):
            break
        try:
            shutil.rmtree(cand)
            break
        except Exception:
            time.sleep(1.0)
            cand = "%s-%d" % (REPO, attempt + 1)
    REPO = cand
    shutil.copytree(FIX, REPO)
    g = ["git", "-C", REPO]
    subprocess.run(g + ["init", "-q", "-b", "main"], check=True)
    subprocess.run(g + ["config", "core.autocrlf", "false"], check=True)
    subprocess.run(g + ["-c", "user.name=T", "-c", "user.email=t@e.com", "add", "many.py"], check=True)
    subprocess.run(g + ["-c", "user.name=T", "-c", "user.email=t@e.com", "commit", "-q", "-m", "base"], check=True)


def reset_layout(rec):
    for f in os.listdir(rec):
        if f.startswith("layout."):
            os.remove(os.path.join(rec, f))


def seed(tag, dark=True):
    rec = os.path.join(OUT, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    reset_layout(rec)
    sp = os.path.join(rec, "settings.toml")
    if dark:
        open(sp, "w", encoding="utf-8", newline="\n").write('[appearance]\ntheme = "dark"\n')
    elif os.path.exists(sp):
        os.remove(sp)  # default boot = light; the #e3ebfe pill token is the LIGHT value
    return rec


def run(tag, steps, at, dark=True):
    rec = seed(tag, dark)
    sp = os.path.join(OUT, tag + ".script.json")
    json.dump(steps, open(sp, "w", encoding="utf-8"), indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    snap = os.path.join(OUT, tag + ".png")
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    argv = [EXE, "--open", REPO, "--size", "1440x900", "--script", sp,
            "--tree", tp, "--at", str(at), "--snap", snap]
    with open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as e:
        p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=e, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        while p.poll() is None and time.time() - t0 < at + 60.0:
            time.sleep(0.25)
        rc = p.poll()
        if rc is None:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "killed"
    print("== %s rc=%s pid=%s tree=%s png=%s" % (tag, rc, p.pid, os.path.exists(tp), os.path.exists(snap)), flush=True)
    return {"tag": tag, "rc": rc, "pid": p.pid, "tree": tp, "snap": snap}


def crop_hash(png, band=BAND):
    if not os.path.exists(png):
        return None
    im = Image.open(png).convert("RGB")
    s = im.width / 1440.0
    return hashlib.sha256(im.crop(tuple(int(v * s) for v in band)).tobytes()).hexdigest()[:16]


def load(tree):
    try:
        return json.load(open(tree, encoding="utf-8"))
    except Exception:
        return {"elements": []}


def vp_elements(tree):
    return [e for e in load(tree).get("elements") or [] if (e.get("path") or "").endswith("/code-editor/scroll-scroll-area/scroll")]


def bars(tree):
    return [(e.get("path"), e.get("opacity"), e.get("rect"))
            for e in load(tree).get("elements") or []
            if (e.get("path") or "").endswith(VPBAR)]


make_fixture_repo()

BASE = [{"t": 2.0, "type": "double-click", "key": "tree-row-1", "wait_s": 2.0},
        {"t": 4.5, "type": "key", "name": "End", "wait_s": 0.6},
        {"t": 5.5, "type": "tap", "x": 700.0, "y": 400.0, "wait_s": 0.8},
        {"t": 6.5, "type": "wheel", "x": 700.0, "y": 400.0, "dy": -300, "wait_s": 0.6}]
A_PGDN = BASE + [{"t": 7.5, "type": "key", "name": "PageDown", "wait_s": 0.8}]
GB = [{"t": 2.0, "type": "tap", "key": "tree-row-0", "wait_s": 1.2},
      {"t": 3.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2}]

a_idle = run("s0-idle", BASE, 5.4)     # wheel fires at 6.5 -> 5.4 = rest
a_hold = run("s1-hold", BASE, 7.0)     # inside/right after the hold, like worker w1
a_pg = run("s2-pgdn", A_PGDN, 8.0)
a_git = run("g1-git", GB, 8.0, dark=False)

mt = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE)))
bz = os.path.getsize(EXE)
ver = subprocess.run([EXE, "--version"], capture_output=True, text=True).stdout.strip()
check("S0-mirror", bz > 1_000_000 and "0.5.0-alpha1" in ver, "exe mtime=%s bytes=%d version=%r" % (mt, bz, ver))

ed = [e.get("path") for e in load(a_idle["tree"]).get("elements") or [] if "/code-editor" in (e.get("path") or "")]
vp = vp_elements(a_idle["tree"])
check("S1-file-opened-viewport-exists", len(ed) >= 5 and len(vp) == 1,
      "editor nodes=%d vp=%s" % (len(ed), [e.get('path') for e in vp][:1]))

h_idle = crop_hash(a_idle["snap"])
h_hold = crop_hash(a_hold["snap"])
h_pg = crop_hash(a_pg["snap"])
check("S2-wheel-band-changes", bool(h_idle) and bool(h_hold) and h_idle != h_hold,
      "idle=%s hold=%s" % (h_idle, h_hold))

b_hold = bars(a_hold["tree"])
check("S3-bar-opacity-under-hold", len(b_hold) == 1 and (b_hold[0][1] or 0) > 0.0,
      "bar=%s" % (b_hold[:1],))

b_idle = bars(a_idle["tree"])
# ORACLE NOTE (v2 round-1 FAIL was MY script bug, not the product): the v2 predicate
# wrote `(op or 1.0) == 0.0`, and Python folds 0.0 through `or` to 1.0 -- so a
# CORRECT at-rest opacity 0.0 could never pass. Round-1 observed value was already
# the spec state (node mounted, opacity 0.0). v3 reads opacity explicitly.
op_idle = b_idle[0][1] if len(b_idle) == 1 else None
check("S4-bar-invisible-at-rest", op_idle == 0.0,
      "idle bar=%s (node mounted, opacity 0 = no phantom visible bar)" % (b_idle[:1],))

check("S5-pgdn-band-shifts", bool(h_pg) and h_pg != h_hold, "hold=%s pgdn=%s" % (h_hold, h_pg))

pills = {e.get("key"): e.get("fill") for e in load(a_git["tree"]).get("elements") or []
         if (e.get("key") or "").startswith("git-tab-")}
check("S6-git-tab-pill-e3ebfe", "#e3ebfeff" in pills.values(), "pills=%s" % pills)

res = {"hotfix": "hf24 post-swap release sanity", "wave": "hf24 since 07:16",
       "date": time.strftime("%Y-%m-%d %H:%M:%S"), "exe": EXE, "exe_mtime": mt,
       "exe_bytes": bz, "version": ver, "band": BAND,
       "checks": len(CHECKS), "fail": sum(1 for c in CHECKS if not c["pass"]),
       "rows": CHECKS, "pids": PIDS, "never_pids": NEVER,
       "hashes": {"idle": h_idle, "hold": h_hold, "pgdn": h_pg},
       "bars": {"idle": b_idle, "hold": b_hold}}
json.dump(res, open(os.path.join(OUT, "results-release-sanity.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print("TOTAL %d checks, %d FAIL pids=%s" % (res["checks"], res["fail"], PIDS))

for pid in PIDS:
    subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True)
sys.exit(1 if res["fail"] else 0)
