# hf24 live A/B: editor wheel/PgDn/bar lanes, before.exe vs after.exe.
# Own PIDs only (user pid 20748 untouched). Fixtures/recents under %TEMP%\v5h24.
import json, os, subprocess, sys, time, shutil, hashlib
from collections import Counter
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h24")
REPO = os.path.join(OUT, "repo")
FIX = os.path.join(OUT, "fixture")
RUN = os.path.join(OUT, "run")
TREE = os.path.join(OUT, "trees")
PNG = os.path.join(OUT, "pngs")
for d in (RUN, TREE, PNG):
    os.makedirs(d, exist_ok=True)
BEFORE = os.path.join(OUT, "before.exe")
AFTER = os.path.join(OUT, "after.exe")

# Far-bottom code band (rows ~29-33): below the tap point/caret, so pixel deltas
# there can ONLY come from viewport scrolling.
BAND = (340, 700, 1370, 820)
# Right-edge strip inside the code viewport where the kit overlay bar lives
# (editor-area right edge = 1400 logical).
STRIP = (1380, 90, 1400, 850)

def crop_hash(png, band=BAND):
    if not os.path.exists(png):
        return None
    im = Image.open(png).convert("RGB")
    s = im.width / 1440.0
    box = tuple(int(v * s) for v in band)
    return hashlib.sha256(im.crop(box).tobytes()).hexdigest()[:16]

def strip_ink(png):
    if not os.path.exists(png):
        return None, None
    im = Image.open(png).convert("RGB")
    s = im.width / 1440.0
    load = im.load()
    cnt = Counter()
    pxs = []
    for yy in range(int(STRIP[1] * s), int(STRIP[3] * s)):
        for xx in range(int(STRIP[0] * s), int(STRIP[2] * s)):
            p = load[xx, yy]
            pxs.append((xx, yy, p))
            cnt[p] += 1
    if not cnt:
        return 0, 0
    bg = cnt.most_common(1)[0][0]
    n, cols = 0, set()
    for xx, yy, (r, g, b) in pxs:
        if abs(r - bg[0]) + abs(g - bg[1]) + abs(b - bg[2]) >= 24:
            n += 1
            cols.add(xx)
    return n, len(cols)

def bar_run(png_a, png_b, x0log=1382, x1log=1397, y0log=90, y1log=830):
    """Longest vertical contiguous run of pixels where arm A differs from arm B
    (bar appears in A only). x-window excludes the accent line at ~1399."""
    ia = Image.open(png_a).convert("RGB")
    ib = Image.open(png_b).convert("RGB")
    sa = ia.width / 1440.0
    la, lb = ia.load(), ib.load()
    best = 0
    best_col = None
    for xx in range(int(x0log * sa), int(x1log * sa)):
        run = 0
        for yy in range(int(y0log * sa), int(y1log * sa)):
            ra, rb = la[xx, yy], lb[xx, yy]
            d = abs(ra[0] - rb[0]) + abs(ra[1] - rb[1]) + abs(ra[2] - rb[2])
            if d >= 20:
                run += 1
                if run > best:
                    best, best_col = run, (xx, yy - run)
            else:
                run = 0
    return best, best_col

def make_fixture_repo():
    global REPO
    if os.path.exists(FIX):
        shutil.rmtree(FIX, ignore_errors=True)
    os.makedirs(FIX)
    with open(os.path.join(FIX, "many.py"), "w", encoding="utf-8") as f:
        for i in range(240):
            f.write("def probe_%03d(value):\n    return value * %d  # marker line %d\n" % (i, i, i))
    # A previous arm's process can briefly lock .git objects (AV/indexer): fall
    # back to a fresh timestamped clone dir instead of fighting the lock.
    cand = REPO
    for attempt in range(6):
        if not os.path.exists(cand):
            break
        try:
            shutil.rmtree(cand)
            break
        except PermissionError:
            time.sleep(1.0)
            cand = "%s-%d" % (REPO, attempt + 1)
    REPO = cand
    shutil.copytree(FIX, REPO)
    subprocess.run(["git", "-C", REPO, "init", "-q", "-b", "main"], check=True)
    subprocess.run(["git", "-C", REPO, "config", "core.autocrlf", "false"], check=True)
    subprocess.run(["git", "-C", REPO, "-c", "user.name=T", "-c", "user.email=t@e.com", "add", "many.py"], check=True)
    subprocess.run(["git", "-C", REPO, "-c", "user.name=T", "-c", "user.email=t@e.com", "commit", "-q", "-m", "base"], check=True)

def mkscript(name, steps):
    p = os.path.join(RUN, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p

def run_arm(exe, arm, script, at):
    rec = os.path.join(OUT, "rec-" + arm)
    if os.path.exists(rec):
        shutil.rmtree(rec)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8") as f:
        f.write('[appearance]\ntheme = "dark"\n')
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    tree = os.path.join(TREE, arm + ".tree.json")
    snap = os.path.join(PNG, arm + ".png")
    cmd = [exe, "--open", REPO, "--size", "1440x900", "--script", script,
           "--tree", tree, "--at", str(at), "--snap", snap]
    errp = os.path.join(RUN, arm + ".err.txt")
    with open(errp, "w", encoding="utf-8") as err:
        p = subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL, stderr=err)
    t0 = time.time()
    while p.poll() is None and time.time() - t0 < at + 30.0:
        time.sleep(0.25)
    rc = p.poll()
    if rc is None:
        p.kill()
        rc = "killed"
    with open(errp, "a", encoding="utf-8") as f:
        f.write("\n[rc=%s pid=%s]\n" % (rc, p.pid))
    return {"arm": arm, "rc": rc, "pid": p.pid, "tree": tree, "snap": snap}

def tree_paths_with(path, needle):
    """List of element paths in the dump containing needle (paths carry keys)."""
    try:
        with open(path, "r", encoding="utf-8") as f:
            data = json.load(f)
    except Exception:
        return []
    out = []
    for e in (data.get("elements") or []):
        pth = e.get("path") or ""
        if needle in pth:
            out.append(pth)
    return out

def tree_bars(path):
    """Editor-area vertical scroll-bar entries: (path, opacity, rect)."""
    try:
        with open(path, "r", encoding="utf-8") as f:
            data = json.load(f)
    except Exception:
        return []
    out = []
    for e in (data.get("elements") or []):
        pth = e.get("path") or ""
        if pth.endswith("/code-editor/scroll-scroll-area/scroll-bar"):
            out.append((pth, e.get("opacity"), e.get("rect")))
    return out

checks = []
def check(cid, ok, detail):
    checks.append({"id": cid, "pass": bool(ok), "detail": detail})
    print("%s %s : %s" % ("PASS" if ok else "FAIL", cid, detail), flush=True)

def main():
    make_fixture_repo()
    base = [{"t": 2.0, "type": "double-click", "key": "tree-row-1", "wait_s": 2.0},
            {"t": 4.5, "type": "key", "name": "End", "wait_s": 0.6},
            {"t": 5.5, "type": "tap", "x": 700.0, "y": 400.0, "wait_s": 0.8},
            {"t": 6.5, "type": "wheel", "x": 700.0, "y": 400.0, "dy": -300, "wait_s": 0.6}]
    s_w = mkscript("s-w", base)
    s_p = mkscript("s-p", base + [{"t": 7.5, "type": "key", "name": "PageDown", "wait_s": 0.8}])
    runs = {}
    for side, exe in (("pre", BEFORE), ("post", AFTER)):
        runs[side + "-w0"] = run_arm(exe, side + "-w0", s_w, 5.4)
        runs[side + "-w1"] = run_arm(exe, side + "-w1", s_w, 7.0)
        runs[side + "-p1"] = run_arm(exe, side + "-p1", s_p, 8.0)

    ed = {a: tree_paths_with(r["tree"], "code-editor") for a, r in runs.items()}
    check("L0-editor-opened", all(len(ed[a]) >= 5 for a in runs),
          "editor subtree sizes: %s" % {a: len(v) for a, v in ed.items()})
    vp_post = [p for p in ed["post-w0"] if p.endswith("/code-editor/scroll-scroll-area/scroll")]
    vp_pre = [p for p in ed["pre-w0"] if p.endswith("/code-editor/scroll-scroll-area/scroll")]
    check("L1-post-scroll-viewport-exists", len(vp_post) == 1, str(vp_post[:2]))
    check("L2-pre-no-scroll-viewport", len(vp_pre) == 0, str(vp_pre[:2]))

    h = {a: crop_hash(r["snap"]) for a, r in runs.items()}
    check("L3-post-wheel-scrolled", bool(h["post-w0"]) and h["post-w0"] != h["post-w1"],
          "w0=%s w1=%s" % (h["post-w0"], h["post-w1"]))
    check("L4-pre-wheel-inert", bool(h["pre-w0"]) and h["pre-w0"] == h["pre-w1"],
          "w0=%s w1=%s" % (h["pre-w0"], h["pre-w1"]))
    check("L5-post-pgdn-scrolls", bool(h["post-p1"]) and h["post-p1"] != h["post-w1"],
          "w1=%s p1=%s" % (h["post-w1"], h["post-p1"]))
    check("L6-pre-pgdn-inert", bool(h["pre-p1"]) and h["pre-p1"] == h["pre-w1"],
          "w1=%s p1=%s" % (h["pre-w1"], h["pre-p1"]))

    n_post, c_post = strip_ink(runs["post-w1"]["snap"])
    # Tree-dump lanes: the vertical bar node exists ONLY on the post side, and
    # carries opacity > 0 (kit reveal) while the wheel hold is still open.
    bars_post = tree_bars(runs["post-w1"]["tree"])
    bars_pre = tree_bars(runs["pre-w1"]["tree"])
    bar_op = bars_post[0][1] if bars_post else None
    check("L7-post-bar-in-tree-and-held", len(bars_post) == 1 and (bar_op or 0) > 0.5,
          "post bar=%s (edge ink=%d cols=%d)" % (bars_post[:1], n_post, c_post))
    check("L8-pre-no-bar-node", len(bars_pre) == 0, "pre bar nodes: %d" % len(bars_pre))
    # L9: after the keyboard page (independent reveal) the bar holds again, and
    # on the pre side the SAME keyboard input leaves the view pixel-identical.
    bars_p1 = tree_bars(runs["post-p1"]["tree"])
    # Honest overlay lane: after the keyboard page the bar node exists and is
    # mid-fade (opacity > 0 shortly after the reveal; 0 once fully settled).
    check("L9-post-pgdn-bar-shown", len(bars_p1) == 1 and (bars_p1[0][1] or 0) > 0.0,
          "post p1 bar=%s" % (bars_p1[:1],))
    # L10: the pre-side bar NODE is absent even right after keyboard input,
    # and the pre view stays pixel-identical across the whole script.
    bars_pre_p1 = tree_bars(runs["pre-p1"]["tree"])
    check("L10-pre-never-any-bar", all(len(tree_bars(r["tree"])) == 0 for r in runs.values() if r["arm"].startswith("pre")),
          "pre-p1 bar nodes: %d" % len(bars_pre_p1))

    with open(os.path.join(OUT, "live-run.json"), "w", encoding="utf-8") as f:
        json.dump({"runs": runs, "band": BAND, "strip": STRIP, "hashes": h,
                   "bars": {"post_w1": bars_post, "pre_w1": bars_pre},
                   "strip_ink": {"post_w1": [n_post, c_post]}}, f, indent=1)
    fails = [c for c in checks if not c["pass"]]
    with open(os.path.join(OUT, "checks.json"), "w", encoding="utf-8") as f:
        json.dump(checks, f, indent=1)
    print("TOTAL %d checks, %d FAIL" % (len(checks), len(fails)))
    return 1 if fails else 0

if __name__ == "__main__":
    sys.exit(main())
