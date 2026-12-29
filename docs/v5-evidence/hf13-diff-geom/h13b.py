# hf13 part B: live collapse-band + expand-20 probe on a SEEDED repo (v5h13\repo-h13),
# mirroring the w6 unit fixture but with a 40-line unchanged middle run (hidden 34 >
# EXPAND_STEP 20) so one fold tap reveals exactly 20 and the band survives counting down.
# Chain (vm1 r3 / hf7 lane): stripe-commit -> dbl commit-label-1 -> split rows; tap
# gap-1 band -> re-dump. Discipline: Popen+taskkill own PIDs only; NO writes to real repos;
# shop-h7 untouched; fresh GITRUNE_RECENTS_DIR; ASCII-only.
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("H13_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h13")
REPO = os.path.join(OUT, "repo-h13")
GIT = ["git", "-C", REPO, "-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
PIDS = []
ROWS = []


def g(*args):
    r = subprocess.run(GIT + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s/%s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def seed_repo():
    if os.path.exists(REPO):
        shutil.rmtree(REPO, ignore_errors=True)
    os.makedirs(REPO)
    base = ["keep1", "keep2", "old"] + ["pad%d" % i for i in range(1, 41)] + ["tail"]
    open(os.path.join(REPO, "a.txt"), "w", newline="\n").write("\n".join(base) + "\n")
    g("init", "-q", "-b", "main")
    g("config", "core.autocrlf", "false")
    g("add", ".")
    g("commit", "-q", "-m", "base")
    work = ["keep1", "keep2", "CHANGED"] + ["pad%d" % i for i in range(1, 41)] + ["LAST"]
    open(os.path.join(REPO, "a.txt"), "w", newline="\n").write("\n".join(work) + "\n")


def seed_rec(tag):
    rec = os.path.join(OUT, "recb-" + tag)
    if os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": REPO.replace("\\", "/"), "name": "repo-h13",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, sp, at):
    tp = os.path.join(OUT, tag + ".tree.json")
    if os.path.exists(tp):
        os.remove(tp)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--open", REPO, "--script", sp]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed_rec(tag)
    out = open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
    out.close(); err.close()
    print("== %s rc=%s tree=%s" % (tag, rc, os.path.exists(tp)), flush=True)
    return json.load(open(tp, encoding="utf-8-sig")) if os.path.exists(tp) else None


def rect(t, key):
    if not t:
        return None
    for e in t.get("elements", []):
        if str(e.get("key") or "") == key:
            r = e.get("rect")
            if r:
                return [float(x) for x in r]
    return None


def label(t, key):
    if not t:
        return None
    for e in t.get("elements", []):
        if str(e.get("key") or "") == key:
            return e.get("label") or e.get("text")
    return None


def chk(name, expect, got, tol=0.75, cite=""):
    ok = got is not None and abs(got - expect) <= tol
    ROWS.append({"check": name, "expect": expect, "got": got, "ok": ok, "cite": cite})
    print("%-44s expect %-10s got %-10s %s  %s" % (name, expect, got, "PASS" if ok else "FAIL", cite), flush=True)


def divs(t):
    return sum(1 for e in (t or {}).get("elements", [])
               if str(e.get("key") or "").startswith("editor-host-tab-r")
               and str(e.get("key") or "").endswith("-div"))


print("exe mtime:", time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))), flush=True)
seed_repo()

OPEN = [
    {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
    {"t": 4.0, "type": "double-click", "key": "commit-label-1", "wait_s": 4.5},
]
t0 = run("h13b_fold", script("h13b_fold", OPEN), 10.5)
if t0:
    gdv = rect(t0, "editor-host-tab-gap-1-div")
    band = rect(t0, "editor-host-tab-gap-1")
    dv = rect(t0, "editor-host-tab-r0-div")
    chk("band h == GAP_H 22", 22.0, band[3] if band else None, cite="fold band constant")
    chk("band gutter w == 30", 30.0, gdv[2] if gdv else None, cite="css:233-236")
    if gdv and dv:
        chk("gutter x continuous", dv[0], gdv[0], cite="rows vs fold lane")
    lab = label(t0, "editor-host-tab-gap-1-L") or label(t0, "editor-host-tab-gap-1")
    ROWS.append({"check": "band label counts 34", "expect": "34 unchanged lines", "got": lab,
                 "ok": bool(lab and "34" in str(lab)), "cite": "40-run minus 3+3 margins"})
    print("%-44s expect %-10s got %-14s %s" % ("band label counts 34", "34 lines", lab,
          "PASS" if lab and "34" in str(lab) else "FAIL"), flush=True)
    d_before = divs(t0)

# tap the band (its left half): reveals EXPAND_STEP 20 -> hidden 34 -> 14, 20 rows join
t1 = run("h13b_exp", script("h13b_exp", OPEN + [{"t": 9.0, "type": "tap", "key": "editor-host-tab-gap-1-L", "wait_s": 2.2}]), 13.0)
if t1:
    d_after = divs(t1)
    band2 = rect(t1, "editor-host-tab-gap-1")
    lab2 = label(t1, "editor-host-tab-gap-1-L") or label(t1, "editor-host-tab-gap-1")
    ok = band2 is not None and d_after == d_before + 20
    ROWS.append({"check": "expand-20: +20 divider rows", "expect": d_before + 20, "got": d_after,
                 "ok": ok, "cite": "one -div per split row; step reveals 20 (diff.rs EXPAND_STEP)"})
    print("%-44s expect %-10s got %-10s %s" % ("expand-20: +20 divider rows", d_before + 20, d_after,
          "PASS" if ok else "FAIL"), flush=True)
    ROWS.append({"check": "expand-20: band counts down", "expect": "14 unchanged lines", "got": lab2,
                 "ok": bool(lab2 and "14" in str(lab2)), "cite": "34 hidden minus 20"})
    print("%-44s expect %-10s got %-14s %s" % ("expand-20: band counts down", "14 lines", lab2,
          "PASS" if lab2 and "14" in str(lab2) else "FAIL"), flush=True)
    r0 = rect(t1, "editor-host-tab-r0")
    if r0:
        chk("rows stay 22-pitch after expand", 22.0, r0[3], cite="ROW_H ruling holds")

with open(os.path.join(OUT, "resultsb.json"), "w", encoding="utf-8") as f:
    json.dump({"rows": ROWS, "pass": sum(1 for r in ROWS if r["ok"]), "total": len(ROWS),
               "pids": PIDS}, f, indent=1)
print("SUMMARY %d/%d" % (sum(1 for r in ROWS if r["ok"]), len(ROWS)), flush=True)
print("ALL DONE B", flush=True)
