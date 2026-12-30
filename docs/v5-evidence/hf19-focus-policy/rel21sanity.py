# hf19 post-swap RELEASE sanity. Own-PID taskkill only; NEVER the pre-swap user pid 20596
# (that exe is renamed to .2058.exe and killed only after the new window is alive).
# Arms: (1) tree-row-1 tap then stripe-git tap -> blur => fill must be #e9eaeeff (hf19 lane,
# release-in-image proof) + PNG pixel cross-check; (2) dialog buttons still h=28 (hf18 regression)
# via --evidence-action vcs.newBranch; (3) scrim still #00000029 light (hf17b regression).
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\release\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5hands", "rel21")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
LIGHT = '[appearance]\ntheme = "light"\n'
PIDS = []
DONE = {}
checks = []


def add(name, ok, obs, expect, note=""):
    checks.append({"check": name, "pass": bool(ok), "observed": obs, "expected": expect, "note": note})
    print("%-4s %-40s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, expect), flush=True)


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "settings.toml"), "w", newline="\n", encoding="utf-8") as f:
        f.write(LIGHT)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, steps, at, extra=None):
    rec = seed(tag)
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    for p in (tp, pp):
        if os.path.exists(p):
            os.remove(p)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", pp, "--open", SHOP, "--script", sp] + (extra or [])
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    with open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8") as o, \
         open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as e:
        p = subprocess.Popen(argv, stdout=o, stderr=e, env=env)
        PIDS.append(p.pid)
        t0 = time.time()
        try:
            rc = p.wait(timeout=at * 6 + 150)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
            rc = "TIMEOUT"
    DONE[tag] = {"rc": str(rc), "pid": p.pid, "tree": os.path.exists(tp),
                 "png": os.path.exists(pp), "wall": round(time.time() - t0, 1)}
    print("== %s rc=%s tree=%s wall=%ss" % (tag, rc, DONE[tag]["tree"], DONE[tag]["wall"]), flush=True)
    return tp, pp


def bykey(d, key):
    for e in d["elements"]:
        if e.get("key") == key:
            return e
    return None


def px(im, x, y):
    sx = im.width / 1440.0
    r, g, b = im.load()[int(x * sx), int(y * sx)]
    return "#%02x%02x%02x" % (r, g, b)


# ---- 1: tree select + blur on the RELEASE binary -> inactive lane #e9eaee
tp, pp = run("r1", [
    {"t": 2.2, "type": "tap", "key": "tree-row-1", "wait_s": 1.2},
    {"t": 4.0, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
], 7.4)
if DONE["r1"]["tree"]:
    d = json.load(open(tp, encoding="utf-8"))
    row = bykey(d, "tree-row-1")
    f = (row or {}).get("fill")
    add("r1_tree_blur_inactive_release", f == "#e9eaeeff", f, "#e9eaeeff",
        "hf19 #7 inactive lane in the RELEASE image (Tree.module.css:72-78)")
    if row and DONE["r1"]["png"]:
        from PIL import Image
        im = Image.open(pp).convert("RGB")
        r = row["rect"]
        p = px(im, r[0] + r[2] - 30, r[1] + r[3] / 2.0)
        add("r1_tree_blur_pixel_release", p in ("#e9eaee", "#e8e9ed", "#eaeaee"), p, "~#e9eaee",
            "PNG cross-check of the same row")
else:
    add("r1_tree_blur_inactive_release", False, "no tree dump", "#e9eaeeff", "harness failure")

# ---- 2/3: new-branch dialog -> buttons h=28 (hf18) + scrim #00000029 (hf17b)
tp2, pp2 = run("r2", [
    {"t": 2.4, "type": "tap", "key": "tree-row-1", "wait_s": 1.0},
], 7.0, extra=["--evidence-action", "vcs.newBranch"])
if DONE["r2"]["tree"]:
    d2 = json.load(open(tp2, encoding="utf-8"))
    create = bykey(d2, "new-branch-create")
    cancel = bykey(d2, "new-branch-cancel")
    hc = (create or {}).get("rect", [0, 0, 0, 0])[3]
    hx = (cancel or {}).get("rect", [0, 0, 0, 0])[3]
    add("r2_dialog_buttons_still_28", hc == 28.0 and hx == 28.0, "%s / %s" % (hc, hx), "28.0",
        "hf18 Option B lane survives the swap (regression)")
    scrim = bykey(d2, "new-branch-dialog")
    sf = (scrim or {}).get("fill")
    add("r2_scrim_still_29", sf == "#00000029", sf, "#00000029",
        "hf17b light scrim (rgba(0,0,0,.16)) unchanged by hf19")
else:
    add("r2_dialog_buttons_still_28", False, "no tree dump", "28.0", "harness failure")

with open(os.path.join(OUT, "results-release-sanity.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE,
               "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
               "exe_bytes": os.path.getsize(EXE),
               "checks": checks, "pass": sum(1 for c in checks if c["pass"]),
               "fail": sum(1 for c in checks if not c["pass"]),
               "pids": PIDS, "runs": DONE, "never_pids": [20596]}, f, indent=1)
print("TOTAL %d checks / %d FAIL" % (len(checks), sum(1 for c in checks if not c["pass"])), flush=True)
for pid in PIDS:
    subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True)
print("CLEANED OWN PIDS", flush=True)
