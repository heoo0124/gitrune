# Hotfix-11 evidence driver: the remaining hardcoded/+8 date-time renderers on the single
# local-offset lane (menu history_time, notify time_label, stash console clock; the
# github/model day-bucket seams are proven at unit level in results-unit.json).
# Deterministic WITHOUT depending on the box zone: every live arm sets GITRUNE_TZ_OFFSET
# (the hf10 hook) explicitly -- off=0 vs off=28800 on the SAME debug exe; the pair must
# render exactly 8h apart for the same lane.
# Discipline: fresh GITRUNE_RECENTS_DIR per arm; Popen + taskkill OWN pids only; user
# window pid 16636 NEVER touched; no git writes to the real repo; ASCII-only file.
import json, os, re, shutil, subprocess, sys, time

BASE = os.path.join(os.environ["TEMP"], "v5h11")
EXE = os.environ.get("H11_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
REPO_LH = os.path.join(BASE, "repo-lh")
REPO_ST = os.path.join(BASE, "repo-st")
GIT = ["-c", "core.autocrlf=false", "-c", "user.name=h11ev", "-c", "user.email=h11@example.com"]
RESULTS = []
PIDS = []
USER_PIDS = [16636]
FIXED_MS = 1_767_240_000_000  # 2026-01-01T04:00:00Z -- the seeded notification stamp
DT_ONLY = re.compile(r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$")
STAMP = re.compile(r"^(\d{2}):(\d{2}):(\d{2}) ")


def g(repo, *args, date=None):
    e = dict(os.environ)
    if date:
        e["GIT_AUTHOR_DATE"] = date
        e["GIT_COMMITTER_DATE"] = date
    r = subprocess.run(["git", "-C", repo] + GIT + list(args), capture_output=True, text=True, env=e)
    assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def seed_repo(path, stash_epoch=None):
    subprocess.run(["cmd", "/c", "rd", "/s", "/q", path], capture_output=True)
    os.makedirs(path, exist_ok=True)
    g(path, "init", "-q", "-b", "main")
    with open(os.path.join(path, "README.md"), "w", newline="\n", encoding="utf-8") as f:
        f.write("# h11 demo\n")
    with open(os.path.join(path, "a.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("one\n")
    os.makedirs(os.path.join(path, "src"), exist_ok=True)
    with open(os.path.join(path, "src", "main.rs"), "w", newline="\n", encoding="utf-8") as f:
        f.write("fn main() {}\n")
    g(path, "add", "-A")
    g(path, "commit", "-q", "-m", "h11 base", date="@%d +0000" % (int(time.time()) - 3600))
    if stash_epoch:
        with open(os.path.join(path, "a.txt"), "w", newline="\n", encoding="utf-8") as f:
            f.write("stashed change\n")
        g(path, "add", "-A")
        # Pinned author+committer date as an ABSOLUTE epoch ("@<secs> +0000"): the Stash
        # panel's date column reads the stash signature seconds (ide-vcs refs.rs:166), so
        # the input is box-zone-independent and the render is fully predictable.
        g(path, "stash", "push", "-q", "-m", "h11 pinned stash", date="@%d +0000" % stash_epoch)
        # Keep the working tree dirty on a file the stash did NOT touch, so the live
        # Apply op in the evidence arms succeeds.
        with open(os.path.join(path, "README.md"), "w", newline="\n", encoding="utf-8") as f:
            f.write("# h11 demo\ndirty\n")
    with open(os.path.join(path, ".git", "info", "exclude"), "a", encoding="utf-8") as f:
        f.write(".gitrune/\n")


def seed_rec(tag, repo, extra_files=None):
    rec = os.path.join(BASE, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8") as f:
        f.write("[general]\nreopenLastProject = false\n")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": repo.replace("\\", "/"), "name": os.path.basename(repo),
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    for name, obj in (extra_files or {}).items():
        with open(os.path.join(rec, name), "w", encoding="utf-8") as f:
            json.dump(obj, f)
    return rec


def run(tag, repo, rec, steps, at=16.0, extra_env=None, snap=False):
    sp = os.path.join(BASE, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(BASE, tag + ".tree.json")
    argv = [EXE, "--size", "1440x900", "--tree", tp, "--at", str(at), "--fps", "240", "--open", repo]
    if snap:
        argv += ["--snap", os.path.join(BASE, tag + ".png")]
    argv += ["--script", sp]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    env.update(extra_env or {})
    errf = open(os.path.join(BASE, tag + ".err.txt"), "w", encoding="utf-8")
    t0 = time.time()
    p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=errf, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/F", "/PID", str(p.pid), "/T"], capture_output=True)
        rc = "TIMEOUT"
    errf.close()
    print("== %s rc=%s wall=%.1fs env=%s" % (tag, rc, time.time() - t0, extra_env), flush=True)
    return rc, tp, t0, time.time()


def view(tp):
    if not os.path.exists(tp):
        return {"txt": {}, "strs": []}
    with open(tp, encoding="utf-8-sig") as f:
        d = json.load(f)
    els = d.get("elements", [])
    txt = {}
    strs = []
    for e in els:
        k = str(e.get("key") or "")
        for fld in ("text", "label"):
            v = e.get(fld)
            if v:
                strs.append(str(v))
                if k and k not in txt:
                    txt[k] = str(v)
    return {"txt": txt, "strs": strs}


def add(name, ok, detail=""):
    RESULTS.append({"check": name, "pass": bool(ok), "detail": str(detail)[:420]})
    print(("PASS " if ok else "FAIL ") + name + "  | " + str(detail)[:220], flush=True)


def minutes(s):
    m = re.search(r"(\d{1,2}):(\d{2})", s or "")
    return (int(m.group(1)) * 60 + int(m.group(2))) % 1440 if m else None


def near(a, b, tol=6):
    if a is None or b is None:
        return False
    d = abs(a - b)
    return min(d, 1440 - d) <= tol


def clock_at_minutes(off_secs, when):
    return int((when + off_secs) // 60) % 1440


# ---------------------------------------------------------------------------
# E1 menu history_time: Put Label (wall-clock stamp) -> dialog row, two offsets
# ---------------------------------------------------------------------------
seed_repo(REPO_LH)

LH_STEPS = [
    {"t": 1.8, "type": "secondary-click", "key": "tree-row-0", "wait_s": 3.0},
    {"t": 3.4, "type": "tap", "key": "tree-menu-history", "wait_s": 2.0},
    {"t": 4.6, "type": "tap", "key": "tree-menu-putlabel", "wait_s": 2.0},
    {"t": 6.0, "type": "tap", "key": "put-label-value", "wait_s": 2.0},
    {"t": 7.0, "type": "type", "text": "h11mark", "every": 0.05},
    {"t": 8.4, "type": "tap", "key": "put-label-ok", "wait_s": 2.0},
    {"t": 10.0, "type": "secondary-click", "key": "tree-row-0", "wait_s": 2.5},
    {"t": 11.6, "type": "tap", "key": "tree-menu-history", "wait_s": 2.0},
    {"t": 13.0, "type": "tap", "key": "tree-menu-localhistory", "wait_s": 2.0},
]

lh = {}
for tag, off in (("lh-off0", 0), ("lh-off28800", 28800)):
    rec = seed_rec(tag, REPO_LH)
    rc, tp, w0, w1 = run(tag, REPO_LH, rec, LH_STEPS, at=16.0,
                         extra_env={"GITRUNE_TZ_OFFSET": str(off)}, snap=(off == 28800))
    v = view(tp)
    dts = [s for s in v["strs"] if DT_ONLY.match(s)]
    rows = [s for s in v["strs"] if "h11mark" in s]
    stamp_at = w0 + 8.4  # put_label runs late in the script (its store stamps now_ms)
    lh[tag] = {"rc": rc, "dt": dts[-3:], "row": rows[:2], "want": clock_at_minutes(off, stamp_at),
               "off": off, "tree": tp}
    add("E1 menu %s rc==0 and the local-history dialog rendered its stamped row" % tag,
        rc == 0 and bool(dts) and bool(rows), (rc, dts[:1], rows[:1]))

pat = re.compile(r"^\d{4}-(\d{2})-(\d{2}) (\d{2}):(\d{2})$")


def hm(s):
    m = pat.match(s or "")
    return None if not m else (int(m.group(3)) * 60 + int(m.group(4))) % 1440


d0 = lh["lh-off0"]["dt"][-1] if lh["lh-off0"]["dt"] else ""
d8 = lh["lh-off28800"]["dt"][-1] if lh["lh-off28800"]["dt"] else ""
m0, m8 = hm(d0), hm(d8)
add("E1 menu history_time OFF=0 renders the UTC clock of the stamped ms (no hardcoded +8 left)",
    near(m0, lh["lh-off0"]["want"], 12), {"row": d0, "want": "%02d:%02d" % divmod(lh["lh-off0"]["want"], 60)})
add("E1 menu history_time OFF=28800 renders +08:00 (the old hardcoded value, now injected)",
    near(m8, lh["lh-off28800"]["want"], 12), {"row": d8, "want": "%02d:%02d" % divmod(lh["lh-off28800"]["want"], 60)})
diff = (m8 - m0) % 1440 if (m0 is not None and m8 is not None) else None
add("E1 A/B table: same lane two offsets, exactly 8h apart (the offset VALUE drives it)",
    diff is not None and 470 <= diff <= 490,
    {"off0": d0, "off28800": d8, "delta_min": diff})

# ---------------------------------------------------------------------------
# E2 notify time_label: pre-seeded notifications.json, FIXED epoch ms (declared)
# ---------------------------------------------------------------------------
NOTIF = {"v": 1, "items": [{
    "id": 1, "key": "h11.fixed", "level": "info", "title": "h11 seeded notification",
    "body": "fixed stamp", "actions": [], "time": FIXED_MS, "read": False,
    "verbatim": True, "balloon": False, "sticky": False, "group": "system", "logged": True}]}
NOTIF_STEPS = [{"t": 1.8, "type": "tap", "key": "stripe-button-notifications", "wait_s": 3.0}]

nv = {}
for tag, off in (("nt-off0", 0), ("nt-off28800", 28800)):
    rec = seed_rec(tag, REPO_LH, extra_files={"notifications.json": NOTIF})
    rc, tp, w0, w1 = run(tag, REPO_LH, rec, NOTIF_STEPS, at=7.0,
                         extra_env={"GITRUNE_TZ_OFFSET": str(off)}, snap=(off == 28800))
    v = view(tp)
    got = v["txt"].get("notif-entry-1-time", "")
    nv[tag] = {"rc": rc, "got": got, "off": off, "tree": tp}
    add("E2 notify %s rc==0 and the history row's time rendered" % tag, rc == 0 and got != "", (rc, got))

add("E2 time_label OFF=0 on FIXED_MS(2026-01-01T04:00:00Z) == '04:00' (UTC frame, exact)",
    nv["nt-off0"]["got"] == "04:00", nv["nt-off0"]["got"])
add("E2 time_label OFF=28800 on the SAME ms == '12:00' (local frame, exact 8h shift)",
    nv["nt-off28800"]["got"] == "12:00", nv["nt-off28800"]["got"])
add("E2 A/B table: identical stored ms, two renderings 8h apart (reads the offset, not a constant)",
    nv["nt-off0"]["got"] == "04:00" and nv["nt-off28800"]["got"] == "12:00",
    {"off0": nv["nt-off0"]["got"], "off28800": nv["nt-off28800"]["got"], "ms": FIXED_MS})

# ---------------------------------------------------------------------------
# E3a stash panel date column (the hf10 time_detail lane on a git-side pinned stamp)
#     E3b stash console HH:MM:SS clock (the hf11 lane) on a live Apply Cmd line.
# The stash entry's date is pinned to an ABSOLUTE epoch (now-100min, so the Today/Yesterday
# bucket is exercised); expectations are computed in python per arm offset -> box zone
# irrelevant. Offsets come from the hook, not the machine.
# ---------------------------------------------------------------------------
PIN_EPOCH = int(time.time()) - 6000
PIN_MS = PIN_EPOCH * 1000


def expect_detail(ms, now_ms, off):
    """Mirror of log::format_timestamp_at on the Today/Yesterday lanes (< 24 h apart)."""
    day = lambda x: (x + off * 1000) // 86_400_000
    hh = int(((ms + off * 1000) // 60_000) % 1440)
    clock = "%02d:%02d" % (hh // 60, hh % 60)
    if day(ms) == day(now_ms):
        return "Today " + clock
    if day(ms) == day(now_ms) - 1:
        return "Yesterday " + clock
    return "OLDER"


PANEL_STEPS = [
    {"t": 1.8, "type": "tap", "key": "stripe-button-git", "wait_s": 3.0},
    {"t": 3.8, "type": "tap", "key": "git-tab-stashes", "wait_s": 2.5},
]
st_panel = {}
for tag, off in (("spa-off0", 0), ("spa-off28800", 28800)):
    seed_repo(REPO_ST, stash_epoch=PIN_EPOCH)
    rec = seed_rec(tag, REPO_ST)
    rc, tp, w0, w1 = run(tag, REPO_ST, rec, PANEL_STEPS, at=8.5,
                         extra_env={"GITRUNE_TZ_OFFSET": str(off)}, snap=(off == 28800))
    v = view(tp)
    got = v["txt"].get("stash-time-0", "")
    want = expect_detail(PIN_MS, int((w0 + 8.5) * 1000), off)
    st_panel[tag] = {"rc": rc, "got": got, "want": want, "off": off}
    add("E3a stash %s rc==0 and the row's date column rendered" % tag, rc == 0 and got != "", (rc, got))

g0 = st_panel["spa-off0"]["got"]
g8 = st_panel["spa-off28800"]["got"]
add("E3a date column OFF=0 == python's UTC-frame render (bucket + clock)",
    g0 == st_panel["spa-off0"]["want"], {"got": g0, "want": st_panel["spa-off0"]["want"]})
add("E3a date column OFF=28800 == python's +08:00 render for the SAME git stamp",
    g8 == st_panel["spa-off28800"]["want"], {"got": g8, "want": st_panel["spa-off28800"]["want"]})
add("E3a A/B table: same pinned ms, the two arms differ (8h clock shift, bucket may roll)",
    g0 != g8 and minutes(g0) is not None and minutes(g8) is not None
    and (minutes(g8) - minutes(g0)) % 1440 in (479, 480, 481),
    {"off0": g0, "off28800": g8})

ST_STEPS = [
    {"t": 1.8, "type": "tap", "key": "stripe-button-git", "wait_s": 3.0},
    {"t": 3.8, "type": "tap", "key": "git-tab-stashes", "wait_s": 2.5},
    {"t": 6.4, "type": "tap", "key": "stash-apply", "wait_s": 2.5},
    {"t": 9.4, "type": "tap", "key": "git-tab-console", "wait_s": 2.5},
]
st = {}
for tag, off in (("st-off0", 0), ("st-off28800", 28800)):
    seed_repo(REPO_ST, stash_epoch=PIN_EPOCH)
    rec = seed_rec(tag, REPO_ST)
    rc, tp, w0, w1 = run(tag, REPO_ST, rec, ST_STEPS, at=15.0,
                         extra_env={"GITRUNE_TZ_OFFSET": str(off)}, snap=(off == 28800))
    v = view(tp)
    stamps = [s for k, s in v["txt"].items() if k.startswith("git-console-time-")]
    apply_lines = [s for s in v["strs"] if STAMP.match(s or "") and "Apply" in s]
    st[tag] = {"rc": rc, "stamps": stamps[:4], "apply": apply_lines[:2],
               "off": off, "apply_at": w0 + 6.4, "tree": tp}
    add("E3b stash %s rc==0 and the Apply console line with its clock rendered" % tag,
        rc == 0 and bool(apply_lines), (rc, apply_lines[:1]))

c0 = minutes(st["st-off0"]["apply"][0]) if st["st-off0"]["apply"] else None
c8 = minutes(st["st-off28800"]["apply"][0]) if st["st-off28800"]["apply"] else None
add("E3b console clock OFF=0 follows UTC now of the Apply stamp (window +/-12 min)",
    near(c0, clock_at_minutes(0, st["st-off0"]["apply_at"]), 12),
    {"got": st["st-off0"]["apply"], "want": "%02d:%02d" % divmod(clock_at_minutes(0, st["st-off0"]["apply_at"]), 60)})
add("E3b console clock OFF=28800 follows +08:00 now (no hardcoded +8 left)",
    near(c8, clock_at_minutes(28800, st["st-off28800"]["apply_at"]), 12),
    {"got": st["st-off28800"]["apply"], "want": "%02d:%02d" % divmod(clock_at_minutes(28800, st["st-off28800"]["apply_at"]), 60)})
diff3 = (c8 - c0) % 1440 if (c0 is not None and c8 is not None) else None
add("E3b A/B table: same op, two offsets, 8h apart on the console clock",
    diff3 is not None and 465 <= diff3 <= 495,
    {"off0": st["st-off0"]["apply"], "off28800": st["st-off28800"]["apply"], "delta_min": diff3})

# ---------------------------------------------------------------------------
# GX hygiene: panics, pid discipline, repos intact, no zone leakage between arms
# ---------------------------------------------------------------------------
pan = []
for f in os.listdir(BASE):
    if f.endswith(".err.txt"):
        with open(os.path.join(BASE, f), encoding="utf-8", errors="replace") as fp:
            t = fp.read()
        if "panicked" in t or "RUST_BACKTRACE" in t:
            pan.append(f)
add("GX no panics across all six arms", not pan, pan[:4])
add("GX user pid 16636 never in our Popen/taskkill list", not any(p in USER_PIDS for p in PIDS), PIDS)
ok_repo = (g(REPO_LH, "rev-list", "--count", "HEAD").strip() == "1"
           and g(REPO_ST, "rev-list", "--count", "HEAD").strip() == "1"
           and g(REPO_ST, "stash", "list").strip() != "")
add("GX evidence repos intact after the runs (lh HEAD 1 commit; st HEAD 1 commit + the stash kept)", ok_repo,
    (g(REPO_LH, "rev-list", "--count", "HEAD").strip(), g(REPO_ST, "rev-list", "--count", "HEAD").strip(),
     g(REPO_ST, "stash", "list").strip()[:80]))

npass = sum(1 for r in RESULTS if r["pass"])
out = {
    "hotfix": "2026-12-29-11",
    "exe": EXE,
    "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
    "machine_local": time.strftime("%Y-%m-%d %H:%M:%S %z", time.localtime()),
    "note_zone": "all arms set GITRUNE_TZ_OFFSET explicitly; box zone irrelevant",
    "fixed_ms": FIXED_MS,
    "pinned_stash_epoch": PIN_EPOCH,
    "ab": {"menu": {k: {x: y for x, y in vv.items() if x != "tree"} for k, vv in lh.items()},
           "notify": nv,
           "stash_panel": {k: {x: y for x, y in vv.items() if x != "tree"} for k, vv in st_panel.items()},
           "stash_console": {k: {x: y for x, y in vv.items() if x != "tree"} for k, vv in st.items()}},
    "pids": PIDS, "user_pids_untouched": USER_PIDS,
    "checks": RESULTS, "pass": npass, "total": len(RESULTS),
}
with open(os.path.join(BASE, "results.json"), "w", encoding="utf-8") as f:
    json.dump(out, f, indent=1)
print("SUMMARY: %d/%d  PIDS=%s" % (npass, len(RESULTS), PIDS), flush=True)
sys.exit(0 if npass == len(RESULTS) else 1)
