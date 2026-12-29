# Hotfix-10 evidence driver: log date buckets + HH:mm on the SYSTEM LOCAL zone.
# A/B across two exe images (before.exe = release 19:02 pre-fix, rel.exe = release
# 21:37 post-fix) on ONE seeded demo repo, so the only variable is the binary.
# Discipline: Popen + taskkill OWN pids only; user window pid 21796 NEVER; NO git
# writes to the real repo; NO src/docs edits; fresh GITRUNE_RECENTS_DIR per arm.
import json, os, re, shutil, subprocess, sys, time

BASE = os.environ.get("H10_OUT") or os.path.join(os.environ["TEMP"], "v5h10")
os.makedirs(BASE, exist_ok=True)
REPO = os.path.join(BASE, "repo")
BEFORE = os.path.join(BASE, "before.exe")   # release 19:02:44 image, pre-hotfix
AFTER = os.path.join(BASE, "rel.exe")       # release 21:37:40 image, post-hotfix
GIT = ["git", "-C", REPO, "-c", "core.autocrlf=false", "-c", "user.name=heoo0124",
       "-c", "user.email=heoo0124@example.com"]
RESULTS = []
PIDS = []
USER_PIDS = [21796]


def g(*args, date=None):
    e = dict(os.environ)
    if date:
        e["GIT_AUTHOR_DATE"] = date
        e["GIT_COMMITTER_DATE"] = date
    r = subprocess.run(GIT + list(args), capture_output=True, text=True, env=e)
    assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def stamp(minutes_ago):
    # LOCAL wall time -> git records it with the machine's own +08:00 offset.
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(time.time() - minutes_ago * 60))


def local_hhmm(minutes_ago=0):
    return time.strftime("%H:%M", time.localtime(time.time() - minutes_ago * 60))


def seed():
    if os.path.exists(REPO):
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", REPO], capture_output=True)
        time.sleep(0.5)
    os.makedirs(REPO, exist_ok=True)
    g("init", "-q", "-b", "main")
    with open(os.path.join(REPO, "a.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("one\n")
    g("add", "-A")
    # row 1: 100 min back, still the SAME local day -> forces the "Today HH:mm" lane
    # (a commit authored NOW would fall in the offset-invariant "Moments ago" /
    #  "N min ago" lanes, which prove nothing about the zone).
    g("commit", "-q", "-m", "h10 anchor commit", date=stamp(100))
    with open(os.path.join(REPO, "b.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("two\n")
    g("add", "-A")
    # row 0: authored NOW at current LOCAL wall time
    g("commit", "-q", "-m", "h10 now commit")
    # keep the app's own .gitrune writes out of porcelain
    os.makedirs(os.path.join(REPO, ".gitrune"), exist_ok=True)
    open(os.path.join(REPO, ".git", "info", "exclude"), "a", encoding="utf-8").write(".gitrune/\n")


def seed_rec(tag):
    rec = os.path.join(BASE, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8") as f:
        f.write("[general]\nreopenLastProject = false\n")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": REPO.replace("\\", "/"), "name": "repo",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, exe, at=40, tree_at=16.0):
    rec = seed_rec(tag)
    steps = [{"t": 2.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.4},
             {"t": 6.4, "type": "tap", "key": "git-tab-log", "wait_s": 4.0}]
    sp = os.path.join(BASE, "%s.script.json" % tag)
    json.dump(steps, open(sp, "w", encoding="utf-8"))
    tp = os.path.join(BASE, "%s.tree.json" % tag)
    argv = [exe, "--size", "1440x900", "--tree", tp, "--at", str(at), "--fps", "240",
            "--open", REPO, "--script", sp, "--tree-at", str(tree_at)]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    errf = open(os.path.join(BASE, "%s.err.txt" % tag), "w", encoding="utf-8")
    t0 = time.time()
    p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=errf, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/F", "/PID", str(p.pid), "/T"], capture_output=True)
        rc = "TIMEOUT"
    errf.close()
    print("== %s rc=%s wall=%.1fs" % (tag, rc, time.time() - t0), flush=True)
    return rc, tp


def view(tp):
    if not os.path.exists(tp):
        return {"ks": [], "txt": {}, "lab": {}, "texts": []}
    d = json.load(open(tp, encoding="utf-8-sig"))
    els = d.get("elements", [])
    txt, lab = {}, {}
    for e in els:
        k = str(e.get("key") or "")
        if not k:
            continue
        if e.get("text") and k not in txt:
            txt[k] = str(e.get("text"))
        if e.get("label") and k not in lab:
            lab[k] = str(e.get("label"))
    return {"ks": [str(e.get("key")) for e in els if e.get("key")], "txt": txt, "lab": lab,
            "texts": [str(e.get("text")) for e in els if e.get("text")]}


def add(name, ok, detail=""):
    RESULTS.append({"check": name, "pass": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + "  | " + str(detail)[:220], flush=True)


def hhmm(s):
    m = re.search(r"(\d{1,2}):(\d{2})", s or "")
    return (int(m.group(1)) * 60 + int(m.group(2))) if m else None


seed()
porc = g("status", "--porcelain").strip()
ct = [int(x) for x in g("log", "-2", "--format=%ct").split()]
subj = g("log", "-2", "--format=%s").split("\n")
local_anchor = local_hhmm(100)
local_now = local_hhmm(0)
print("seed: subjects=%s porcelain=%r anchor_local=%s now_local=%s" %
      (subj, porc, local_anchor, local_now), flush=True)

add("S1 demo repo seeded: 2 commits, subjects as designed",
    subj[0] == "h10 now commit" and subj[1] == "h10 anchor commit", subj)
add("S2 porcelain clean after seeding (gitrune/ excluded)", porc == "", porc.replace("\n", " | "))
add("S3 anchor commit authored 100 min back (forces the Today HH:mm lane)",
    95 * 60 <= ct[0] - ct[1] <= 105 * 60, "delta=%ss (now=%s anchor=%s)" % (ct[0] - ct[1], ct[0], ct[1]))

ARMS = {}
for tag, exe in (("before", BEFORE), ("after", AFTER)):
    rc, tp = run(tag, exe)
    v = view(tp)
    ARMS[tag] = (rc, v)
    add("%s rc=0 (log tab adopted rows)" % tag,
        rc == 0 and bool([k for k in v["ks"] if re.match(r"^log-row-\d+$", k)]),
        (rc, len([k for k in v["ks"] if re.match(r"^log-row-\d+$", k)])))
    print("%s dates: %r" % (tag, [v["txt"].get("log-col-date-%d" % i, "") for i in range(2)]), flush=True)

vb, v_after = ARMS["before"][1], ARMS["after"][1]
db0, db1 = v_after["txt"].get("log-col-date-0", ""), v_after["txt"].get("log-col-date-1", "")
pb0, pb1 = vb["txt"].get("log-col-date-0", ""), vb["txt"].get("log-col-date-1", "")

# ---- the A/B: row 0 (authored now) + row 1 (100 min back, same local day) ----
add("A/B row-0 after: 'Moments ago' or 'N min ago' (delta lanes are offset-invariant)",
    bool(re.match(r"^(Moments ago|\d+ min ago)$", db0)), db0)
add("A/B row-0 before == after (delta lane unchanged by the fix)", db0 == pb0, (pb0, db0))
add("A/B row-1 after reads TODAY bucket with LOCAL hh:mm == python now(tz=+08) -100min +/-1",
    db1.startswith("Today ") and abs((hhmm(db1) or 0) - (hhmm(local_anchor) or 0)) <= 1,
    (db1, "local=%s" % local_anchor))
add("A/B row-1 before shows the BUG: UTC hour (local-8) in the Today bucket",
    pb1.startswith("Today ") and abs((hhmm(pb1) or 0) - ((hhmm(local_anchor) or 0) - 480)) <= 1,
    (pb1, "local=%s expected_utc=%s" % (local_anchor, local_anchor)))
add("A/B table: before != after on the same repo (8h shift proven live)",
    pb1 != db1 and hhmm(db1) is not None and hhmm(pb1) is not None
    and abs((hhmm(db1) or 0) - (hhmm(pb1) or 0)) in (479, 480, 481),
    {"before_row1": pb1, "after_row1": db1, "before_row0": pb0, "after_row0": db0})

# ---- evidence 2: status clock still LOCAL on both arms (regression) ----
for tag, v in (("before", vb), ("after", v_after)):
    sc = v["txt"].get("status-clock", "") or v["lab"].get("status-clock", "")
    ok = bool(re.match(r"^\d{1,2}:\d{2}$", sc)) and abs((hhmm(sc) or 0) - (hhmm(local_now) or 0)) <= 5
    add("E2 %s status-clock remains local HH:mm" % tag, ok, (sc, "python_local=%s" % local_now))
add("E2 status-clock still renders on the after arm and stays local (no +8h jump)",
    bool(re.match(r"^\d{1,2}:\d{2}$", v_after["txt"].get("status-clock", ""))),
    {"before": vb["txt"].get("status-clock"), "after": v_after["txt"].get("status-clock"),
     "python_local": local_now})

# ---- subjects still render (no collateral damage to the log row model) ----
subs_after = [v_after["txt"].get("log-subject-%d" % i, "") for i in range(2)]
add("E3 after-arm log subjects verbatim (rows intact)",
    subs_after == ["h10 now commit", "h10 anchor commit"], subs_after)

# ---- panics + pid hygiene ----
pan = [f for f in os.listdir(BASE) if f.endswith(".err.txt")
       and ("panicked" in open(os.path.join(BASE, f), encoding="utf-8", errors="replace").read()
            or "RUST_BACKTRACE" in open(os.path.join(BASE, f), encoding="utf-8", errors="replace").read())]
add("GX no panics across both arms", not pan, pan[:4])
add("GX user pid 21796 never in our Popen/taskkill list", not any(p in USER_PIDS for p in PIDS), PIDS)
add("GX repo unchanged by the runs (still 2 commits, clean)",
    g("rev-list", "--count", "--all").strip() == "2" and g("status", "--porcelain").strip() == "",
    (g("rev-list", "--count", "--all").strip(), g("status", "--porcelain").strip().replace("\n", " | ")))


def mt(p):
    return time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(p))) if os.path.exists(p) else "MISSING"


npass = sum(1 for r in RESULTS if r["pass"])
out = {
    "hotfix": "2026-12-29-10",
    "abi": {"before": {"exe": BEFORE, "mtime": mt(BEFORE)}, "after": {"exe": AFTER, "mtime": mt(AFTER)}},
    "builds": {
        "debug": {"exe": r"E:\rust-target\debug\gitrune-desktop.exe",
                  "mtime": mt(r"E:\rust-target\debug\gitrune-desktop.exe")},
        "release": {"canonical": {"exe": r"E:\rust-target\release\gitrune-desktop.exe",
                                  "mtime": mt(r"E:\rust-target\release\gitrune-desktop.exe"),
                                  "note": "locked by user window pid 21796 -> cargo could not replace it"},
                    "fresh_link": {"exe": r"E:\rust-target\release\build\gitrune-desktop\40c2730be8486558\out\gitrune_desktop.exe",
                                   "mtime": mt(r"E:\rust-target\release\build\gitrune-desktop\40c2730be8486558\out\gitrune_desktop.exe"),
                                   "copied_to": AFTER}},
    },
    "machine_local": {"now": local_now, "anchor": local_anchor, "tz_assumed": "+08:00"},
    "ab_table": {"row0": {"before": pb0, "after": db0}, "row1": {"before": pb1, "after": db1},
                 "status_clock": {"before": vb["txt"].get("status-clock"),
                                  "after": v_after["txt"].get("status-clock")}},
    "repo": REPO, "pids": PIDS, "user_pids_untouched": USER_PIDS,
    "git_final": {"oneline": g("log", "--oneline", "-2"), "porcelain": g("status", "--porcelain")},
    "checks": RESULTS, "pass": npass, "total": len(RESULTS),
}
json.dump(out, open(os.path.join(BASE, "results.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY: %d/%d  PIDS=%s" % (npass, len(RESULTS), PIDS), flush=True)
print("A/B: row1 before=%r after=%r | row0 before=%r after=%r | clock %r/%r" %
      (pb1, db1, pb0, db0, vb["txt"].get("status-clock"), v_after["txt"].get("status-clock")))
