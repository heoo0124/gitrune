# Hotfix-11b evidence driver: the LAST same-family leftover -- apps/desktop/src/logview.rs
# `local_string` (Log DETAIL panel: the "on <author date>" text and the key'd
# `log-msg-committer` line) folded onto the hf10/hf11 single local-offset lane.
# Reference `new Date(ms).toLocaleString()` reads LOCAL fields, so the same commit's detail
# dates must move 8 h when only GITRUNE_TZ_OFFSET changes on the SAME debug exe.
# Target: the REAL repo E:\AIProjects\gitrune, commit 5d1b189 (hotfix-9) -- picked because
# its author and committer stamps DIFFER (at=1798543545 -> 2026-12-29 11:25:45Z,
# ct=1798543582 -> 11:26:22Z), so `log::shows_committer` is true and the committer line
# (the key we dump) renders. Predicted renders: OFF=0 -> 11:25 / 11:26 (old UTC frame);
# OFF=28800 -> 19:25 / 19:26 (Asia/Shanghai local, = what git CLI prints on this box).
# Discipline: fresh GITRUNE_RECENTS_DIR per arm; Popen + taskkill OWN pids only; user window
# pid 16636 NEVER touched; no git writes (read-only UI ops on the real repo); ASCII-only file.
import json, os, re, shutil, subprocess, time

BASE = os.path.join(os.environ["TEMP"], "v5h11b")
EXE = os.environ.get("H11_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
REPO = r"E:\AIProjects\gitrune"
SUBJECT = "hotfix-9 pending-job wake lane"  # 5d1b189 -- divergent author/committer stamps
AUTHOR_UTC = "2026-12-29 11:25"
COMMIT_UTC = "2026-12-29 11:26"
AUTHOR_LOCAL = "2026-12-29 19:25"
COMMIT_LOCAL = "2026-12-29 19:26"
RESULTS = []
PIDS = []
USER_PIDS = [16636]
DT = re.compile(r"(\d{4}-\d{2}-\d{2} \d{2}:\d{2})")


def seed_rec(tag):
    rec = os.path.join(BASE, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8") as f:
        f.write("[general]\nreopenLastProject = false\n")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": REPO.replace("\\", "/"), "name": "gitrune",
                    "openedAtMs": time.time() * 1000, "branch": "rune-v5"}], f)
    return rec


def run(tag, off, steps, tree_at=26.0, at=34.0, snap=False):
    rec = seed_rec(tag)
    sp = os.path.join(BASE, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(BASE, tag + ".tree.json")
    argv = [EXE, "--size", "1440x900", "--tree", tp, "--at", str(at), "--tree-at", str(tree_at),
            "--fps", "240", "--open", REPO, "--script", sp]
    if snap:
        argv += ["--snap", os.path.join(BASE, tag + ".png")]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    env["GITRUNE_TZ_OFFSET"] = str(off)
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
    print("== %s rc=%s wall=%.1fs TZ_OFFSET=%s" % (tag, rc, time.time() - t0, off), flush=True)
    return rc, tp


def detail(tp):
    """Pull the Log detail panel's two date-bearing strings out of a tree dump."""
    out = {"committer": "", "on": "", "rows": 0, "subject": ""}
    if not os.path.exists(tp):
        return out
    with open(tp, encoding="utf-8-sig") as f:
        d = json.load(f)
    for e in d.get("elements", []):
        k = str(e.get("key") or "")
        v = e.get("text") or e.get("label") or ""
        if re.match(r"^log-row-\d+$", k):
            out["rows"] += 1
        if k == "log-msg-committer":
            out["committer"] = str(v)
        if k == "log-msg-subject":
            out["subject"] = str(v)
        if k == "log-msg-meta1" or (v and v.startswith("on ") and DT.search(str(v))):
            s = str(v)
            if s.startswith("on ") and not out["on"]:
                out["on"] = s
    return out


def add(name, ok, detail_txt=""):
    RESULTS.append({"check": name, "pass": bool(ok), "detail": str(detail_txt)[:420]})
    print(("PASS " if ok else "FAIL ") + name + "  | " + str(detail_txt)[:240], flush=True)


STEPS = [
    {"t": 2.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.4},
    {"t": 6.4, "type": "tap", "key": "git-tab-log", "wait_s": 4.0},
    {"t": 12.0, "type": "tap", "key": "log-row-3", "wait_s": 4.0},
    {"t": 17.0, "type": "tap", "key": "log-row-2", "wait_s": 3.0},
    {"t": 20.5, "type": "tap", "key": "log-row-3", "wait_s": 4.0},
]

arms = {}
for tag, off in (("lv-off0", 0), ("lv-off28800", 28800)):
    rc, tp = run(tag, off, STEPS, snap=(off == 28800))
    arms[tag] = {"rc": rc, "tree": tp}
    arms[tag].update(detail(tp))

a0, a8 = arms["lv-off0"], arms["lv-off28800"]
add("E4 logview lv-off0: rc==0, log rows present, the detail panel rendered 5d1b189's committer line",
    a0["rc"] == 0 and a0["rows"] > 3 and SUBJECT in a0["subject"] and a0["committer"].startswith("Committed by "),
    {"rc": a0["rc"], "rows": a0["rows"], "subject": a0["subject"][:60], "committer": a0["committer"][:80]})
add("E4 logview local_string OFF=0 keeps the old UTC frame: 'on 2026-12-29 11:25' + committed 11:26 (seam offset 0)",
    a0["on"] == "on " + AUTHOR_UTC and COMMIT_UTC in a0["committer"],
    {"on": a0["on"], "committer": a0["committer"]})
add("E4 logview local_string OFF=28800 renders the LOCAL frame: 'on 2026-12-29 19:25' + committed 19:26 (git CLI --date=local agrees)",
    a8["on"] == "on " + AUTHOR_LOCAL and COMMIT_LOCAL in a8["committer"],
    {"on": a8["on"], "committer": a8["committer"]})


def hm(s):
    m = DT.search(s or "")
    if not m:
        return None
    d = m.group(1)
    return int(d[11:13]) * 60 + int(d[14:16]) if d[:10] == "2026-12-29" else (int(d[11:13]) * 60 + int(d[14:16])) % 1440


d_on = (hm(a8["on"]) - hm(a0["on"])) % 1440
d_ct = (hm(a8["committer"]) - hm(a0["committer"])) % 1440
add("E4 A/B: same commit + same exe, only the injected offset changed -> both detail date lines shift exactly 8h (480 min)",
    d_on == 480 and d_ct == 480 and a8["rc"] == 0,
    {"on_delta_min": d_on, "committer_delta_min": d_ct, "off0": a0["on"], "off28800": a8["on"]})

out = {"exe": EXE, "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
       "repo": REPO, "commit": "5d1b189 (at 1798543545 / ct 1798543582)",
       "checks": RESULTS, "pass": sum(1 for r in RESULTS if r["pass"]),
       "fail": sum(1 for r in RESULTS if not r["pass"]), "pids": PIDS, "user_pids_kept": USER_PIDS,
       "arms": {k: {"rc": v["rc"], "committer": v["committer"], "on": v["on"], "rows": v["rows"]} for k, v in arms.items()}}
with open(os.path.join(BASE, "results.json"), "w", encoding="utf-8") as f:
    json.dump(out, f, indent=1, sort_keys=True)
print("SUMMARY logview A/B: %d/%d" % (out["pass"], len(RESULTS)), flush=True)
