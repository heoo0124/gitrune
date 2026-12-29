# Hotfix-10 supplement: GITRUNE_TZ_OFFSET harness-hook proof + debug-arm spot check.
# Same repo/seed as h10.py (re-seeded so the anchor stays ~100 min back), ONE arm per
# env setting, rel.exe only. Proves the zone VALUE (not the code path) drives the bucket.
import json, os, re, shutil, subprocess, time

BASE = os.environ.get("H10_OUT") or os.path.join(os.environ["TEMP"], "v5h10")
REPO = os.path.join(BASE, "repo")
AFTER = os.path.join(BASE, "rel.exe")
DEBUG = r"E:\rust-target\debug\gitrune-desktop.exe"
GIT = ["git", "-C", REPO, "-c", "core.autocrlf=false", "-c", "user.name=heoo0124",
       "-c", "user.email=heoo0124@example.com"]
RESULTS = []
PIDS = []


def g(*args, date=None):
    e = dict(os.environ)
    if date:
        e["GIT_AUTHOR_DATE"] = date
        e["GIT_COMMITTER_DATE"] = date
    r = subprocess.run(GIT + list(args), capture_output=True, text=True, env=e)
    assert r.returncode == 0, "git %s -> %s" % (list(args), r.stderr)
    return r.stdout


def stamp(minutes_ago):
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(time.time() - minutes_ago * 60))


def local_hhmm(minutes_ago=0):
    return time.strftime("%H:%M", time.localtime(time.time() - minutes_ago * 60))


def seed():
    if os.path.exists(REPO):
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", REPO], capture_output=True)
        time.sleep(0.5)
    os.makedirs(REPO, exist_ok=True)
    g("init", "-q", "-b", "main")
    open(os.path.join(REPO, "a.txt"), "w", newline="\n", encoding="utf-8").write("one\n")
    g("add", "-A")
    g("commit", "-q", "-m", "h10 anchor commit", date=stamp(100))
    open(os.path.join(REPO, "b.txt"), "w", newline="\n", encoding="utf-8").write("two\n")
    g("add", "-A")
    g("commit", "-q", "-m", "h10 now commit")
    os.makedirs(os.path.join(REPO, ".gitrune"), exist_ok=True)
    open(os.path.join(REPO, ".git", "info", "exclude"), "a", encoding="utf-8").write(".gitrune/\n")


def run_env(tag, exe, extra_env, at=34, tree_at=16.0):
    rec = os.path.join(BASE, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8").write(
        "[general]\nreopenLastProject = false\n")
    json.dump([{"path": REPO.replace("\\", "/"), "name": "repo",
                "openedAtMs": time.time() * 1000, "branch": "main"}],
              open(os.path.join(rec, "recent.json"), "w", encoding="utf-8"))
    sp = os.path.join(BASE, "%s.script.json" % tag)
    json.dump([{"t": 2.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.4},
               {"t": 6.4, "type": "tap", "key": "git-tab-log", "wait_s": 4.0}],
              open(sp, "w", encoding="utf-8"))
    tp = os.path.join(BASE, "%s.tree.json" % tag)
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    env.update(extra_env)
    argv = [exe, "--size", "1440x900", "--tree", tp, "--at", str(at), "--fps", "240",
            "--open", REPO, "--script", sp, "--tree-at", str(tree_at)]
    errf = open(os.path.join(BASE, "%s.err.txt" % tag), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=errf, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/F", "/PID", str(p.pid), "/T"], capture_output=True)
        rc = "TIMEOUT"
    errf.close()
    print("== %s rc=%s env=%s" % (tag, rc, extra_env), flush=True)
    return rc, tp


def view(tp):
    if not os.path.exists(tp):
        return {"ks": [], "txt": {}, "lab": {}, "texts": []}
    d = json.load(open(tp, encoding="utf-8-sig"))
    txt = {}
    for e in d.get("elements", []):
        k = str(e.get("key") or "")
        if k and e.get("text") and k not in txt:
            txt[k] = str(e.get("text"))
    return {"txt": txt}


def add(name, ok, detail=""):
    RESULTS.append({"check": name, "pass": bool(ok), "detail": str(detail)[:300]})
    print(("PASS " if ok else "FAIL ") + name + "  | " + str(detail)[:200], flush=True)


def hhmm(s):
    m = re.search(r"(\d{1,2}):(\d{2})", s or "")
    return (int(m.group(1)) * 60 + int(m.group(2))) if m else None


def near(got, want, tol=2):
    """clock-time proximity with day wrap (bucket already asserted separately)."""
    if got is None:
        return False
    d = abs(got - want)
    return min(d, 1440 - d) <= tol


seed()
local_anchor = local_hhmm(100)
anchor_min = hhmm(local_anchor)
print("anchor local=%s (%d min of day)" % (local_anchor, anchor_min), flush=True)

CASES = [
    # tag, GITRUNE_TZ_OFFSET, bucket, expected minutes-of-day, why
    ("tz0", "0", "Today", anchor_min - 480,
     "offset 0 reproduces the PRE-FIX UTC render on the FIXED exe"),
    ("tz-5h", "-18000", "Today", anchor_min - 780,
     "-05:00 box: 12:01Z -> 07:01 same local day"),
    ("tz14h", "50400", "Today", anchor_min + 360,
     "+14:00 box: 12:01Z -> 02:01 next UTC-shifted day; now 13:4xZ -> 03:4x same day -> Today"),
]

for tag, off, bucket, want_min, why in CASES:
    rc, tp = run_env("h" + tag, AFTER, {"GITRUNE_TZ_OFFSET": off})
    v = view(tp)
    d1 = v["txt"].get("log-col-date-1", "")
    want = want_min % 1440
    add("HOOK %s TZ_OFFSET=%s -> '%s %02d:%02d' (%s)" % (tag, off, bucket, want // 60, want % 60, why),
        rc == 0 and d1.startswith(bucket + " ") and near(hhmm(d1), want),
        (d1, "want %s %02d:%02d" % (bucket, want // 60, want % 60)))

# debug exe, default zone: the fix is live in the debug image too
dbg_mtime = time.strftime("%H:%M", time.localtime(os.path.getmtime(DEBUG)))
rc, tp = run_env("hdbg", DEBUG, {})
v = view(tp)
d1 = v["txt"].get("log-col-date-1", "")
sc = v["txt"].get("status-clock", "")
add("DBG debug exe (%s image) default zone: Today == local hour" % dbg_mtime,
    rc == 0 and d1.startswith("Today ") and near(hhmm(d1), anchor_min), (d1, "local=%s" % local_anchor))
add("DBG debug exe status-clock local HH:mm",
    bool(re.match(r"^\d{1,2}:\d{2}$", sc)) and near(hhmm(sc), hhmm(local_hhmm(0)), 5), sc)

npass = sum(1 for r in RESULTS if r["pass"])
out = {"supplement": "tz-hook + debug arm", "pids": PIDS, "checks": RESULTS,
       "pass": npass, "total": len(RESULTS)}
json.dump(out, open(os.path.join(BASE, "results-hook.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY hook: %d/%d PIDS=%s" % (npass, len(RESULTS), PIDS), flush=True)
