# hf23 step8: post-swap release sanity on the NEW canonical release exe (rel24, pid-free).
# Own PIDs only; the user window 20748 is NEVER touched.
#  A) syntax lane (hf23's own claim on release): es-demo app.py via tree double-click,
#     PNG mode-of-stroke-core on the keyword(def) zone -> light keyword == #0033b3
#     (PaintTextRun colors are paint-snapshot, not in --tree, so this is the treeless arm)
#  B1) regression spot: tree-row-0 tap -> stripe-button-git -> git-tab pill fill #e3ebfe
#     (hf17a tab-selected lane on the release build)
#  B2) regression spot: --evidence-action vcs.newBranch opens the dialog -> buttons
#     new-branch-create / new-branch-cancel ride the Large band h==28.0 (hf18 scheme B)
import json, os, shutil, subprocess, time
from collections import Counter
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h23rel")
shutil.rmtree(OUT, ignore_errors=True)
os.makedirs(OUT, exist_ok=True)
EXE = r"E:\rust-target\release\gitrune-desktop.exe"
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "es-demo")
PIDS = []


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "es-demo",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, steps, at, extra=None):
    sp = None
    if steps:
        sp = os.path.join(OUT, tag + ".script.json")
        with open(sp, "w", encoding="utf-8") as f:
            json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(tag)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(OUT, tag + ".png"),
            "--open", SHOP]
    if sp:
        argv += ["--script", sp]
    if extra:
        argv += extra
    with open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as e:
        p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=e, env=env)
        PIDS.append(p.pid)
        try:
            rc = p.wait(timeout=int(at * 6) + 240)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    print("== %s rc=%s tree=%s" % (tag, rc, os.path.exists(tp)), flush=True)
    return tp, rc


# ---- leg A: release pixel arm, keyword(def) zone, light (default boot) ----
OPEN = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}]
tpA, rcA = run("san-h1", OPEN, 6.2)

BG = {"light": [(255, 255, 255)]}
ZONES = {"keyword(def)": (327, 88, 349, 104)}


def mode_of(png, zone, pal):
    im = Image.open(png).convert("RGB")
    s = im.width / 1440.0
    x0, y0, x1, y1 = zone
    c = Counter()
    for yy in range(int(y0 * s), int(y1 * s)):
        for xx in range(int(x0 * s), int(x1 * s)):
            r, g, b = im.load()[xx, yy]
            if all(abs(r - bg[0]) + abs(g - bg[1]) + abs(b - bg[2]) >= 60 for bg in BG[pal]):
                c[(r, g, b)] += 1
    if not c:
        return None, "no ink pixels"
    (r, g, b), n = c.most_common(1)[0]
    return "#%02x%02x%02x" % (r, g, b), "n=%d top=%s" % (n, [("#%02x%02x%02x" % k, v) for k, v in c.most_common(3)])


# ---- leg B1: git-tab pill ----
GB = [{"t": 2.0, "type": "tap", "key": "tree-row-0", "wait_s": 1.2},
      {"t": 3.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2}]
tpB, rcB = run("san-h2", GB, 8.0)

# ---- leg B2: new-branch dialog via real dispatch (evidence-action), buttons h28 ----
# hf18 c3 recipe: git window open first, then --evidence-action vcs.newBranch
GC = [{"t": 1.7, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2}]
tpC, rcC = run("san-h3", GC, 9.0, extra=["--evidence-action", "vcs.newBranch"])

rows = []


def add(cid, desc, detail, ok):
    rows.append({"id": cid, "desc": desc, "detail": detail, "verdict": "PASS" if ok else "FAIL"})
    print("%-6s %-58s %s" % ("PASS" if ok else "FAIL", desc, detail), flush=True)


if rcA == 0:
    png = os.path.join(OUT, "san-h1.png")
    got, note = mode_of(png, ZONES["keyword(def)"], "light")
    add("R1", "release keyword lane: mode-of-stroke #0033b3 (light, app.py)",
        "got=%s %s" % (got, note), got == "#0033b3")
    # second zone as witness: number lane rides --syn-number #1750eb
    got2, note2 = mode_of(png, (474, 110, 554, 126), "light")
    add("R2", "release number lane: mode-of-stroke #1750eb (light)",
        "got=%s %s" % (got2, note2), got2 == "#1750eb")
else:
    add("R0", "sanity leg A rc", "rc=%s" % rcA, False)

if rcB == 0:
    j = json.load(open(tpB, encoding="utf-8"))
    pills = {e.get("key"): e.get("fill") for e in j["elements"]
             if (e.get("key") or "").startswith("git-tab-")}
    add("R3", "git-tab pill #e3ebfe on release (hf17a lane regression)",
        "pills=%s" % pills, "#e3ebfeff" in pills.values())
else:
    add("R0b", "sanity leg B1 rc", "rc=%s" % rcB, False)

if rcC == 0:
    j2 = json.load(open(tpC, encoding="utf-8"))
    btns = {e.get("key"): e.get("rect") for e in j2["elements"]
            if (e.get("key") or "") in ("new-branch-create", "new-branch-cancel")}
    hs = {k: (v[3] if v else None) for k, v in btns.items()}
    ok = len(btns) == 2 and all(h == 28.0 for h in hs.values())
    add("R4", "dialog buttons h28 (hf18 Large band) on release",
        "rects=%s" % {k: v for k, v in btns.items()}, ok)
    card = next((e for e in j2["elements"] if e.get("key") == "new-branch-card"), None)
    add("R5", "new-branch dialog actually mounted (arm valid)",
        "card=%s" % (card and card.get("rect")), card is not None)
else:
    add("R0c", "sanity leg B2 rc", "rc=%s" % rcC, False)

nfail = sum(1 for r in rows if r["verdict"] == "FAIL")
res = {"wave": "hf23 post-swap release sanity", "exe": EXE,
       "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
       "exe_bytes": os.path.getsize(EXE), "version": "gitrune-desktop 0.5.0-alpha1",
       "batch": "hf23 since 05:20 (swap: .0520 renamed+deleted, new canonical 07:16:26, user window pid 10852 killed after 20748 alive ~12s)",
       "checks": len(rows), "fail": nfail, "rows": rows,
       "pids": PIDS, "never_pids": [20748]}
with open(os.path.join(OUT, "results-release-sanity.json"), "w", encoding="utf-8") as f:
    json.dump(res, f, indent=1, ensure_ascii=False)
print("== SUMMARY checks=%d FAIL=%d pids=%s ==" % (len(rows), nfail, PIDS))

# kill any stragglers of OUR pids only
for pid in PIDS:
    subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True)
