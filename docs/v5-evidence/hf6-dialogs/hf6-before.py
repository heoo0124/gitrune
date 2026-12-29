# Hotfix-6 BEFORE proof: the three deviations ON HEAD 3bc452b (exe copied pre-edit:
# %TEMP%\v5h6\gitrune-desktop-before.exe, mtime 2026-12-29 2:06:41).
# Shows: (a) D-24 Esc does NOT close the conflicts card; (b) D-72 Cancel closes BOTH cards;
# (c) D-73 #1 balloon action deletes the remote branch WITHOUT any card;
#     D-73 #2 held-branch delete shows a raw git error, no card, branch survives.
# Own demo clone shop-h6b + own bare origin (no collision with the AFTER run).
import json, os, shutil, subprocess, sys, time

EXE = os.path.join(os.environ["TEMP"], "v5h6", "gitrune-desktop-before.exe")
OUT = os.path.join(os.environ["TEMP"], "v5h6")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
REPO = os.path.join(DEMO, "shop-h6b")
WT = os.path.join(DEMO, "wt-held-h6b")
ORIGIN = os.path.join(DEMO, "origin-h6b.git")
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RESULTS = []
PIDS = []
USER_PIDS = [12384, 12428, 20240, 24384]


def git(repo, *args):
    r = subprocess.run(["git", "-C", repo] + GITARGS + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def gittolerate(repo, *args):
    return subprocess.run(["git", "-C", repo] + GITARGS + list(args), capture_output=True, text=True)


def robust_rm(d):
    for _ in range(10):
        if not os.path.exists(d):
            return
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", d], capture_output=True)
        time.sleep(0.4)


def seed():
    robust_rm(REPO)
    robust_rm(WT)
    robust_rm(ORIGIN)
    subprocess.run(["git", "init", "--bare", "-q", ORIGIN], check=True)
    shutil.copytree(os.path.join(DEMO, "shop"), REPO, ignore=shutil.ignore_patterns(".git"))
    with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("line1\nline2\nline3\n")
    git(REPO, "init", "-q", "-b", "main")
    git(REPO, "config", "core.autocrlf", "false")
    git(REPO, "add", "-A")
    git(REPO, "commit", "-q", "-m", "base")
    base = git(REPO, "rev-parse", "HEAD").strip()
    git(REPO, "remote", "add", "origin", ORIGIN)
    git(REPO, "push", "-q", "-u", "origin", "main")
    with open(os.path.join(REPO, "local-only.md"), "w", newline="\n", encoding="utf-8") as f:
        f.write("ahead\n")
    # -a does NOT stage untracked files (v1 seed bug: the assert died here) - add first.
    git(REPO, "add", "local-only.md")
    git(REPO, "commit", "-q", "-m", "local ahead")
    git(REPO, "push", "-q", "origin", "%s:refs/heads/beforeme" % base)
    git(REPO, "branch", "held2", base)
    git(REPO, "worktree", "add", "-q", WT.replace("\\", "/"), "held2")


def seedconflict():
    git(REPO, "checkout", "-q", "-b", "featb", "HEAD~1")
    with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("line1\nTHEIRS\nline3\n")
    git(REPO, "commit", "-aq", "-m", "theirs")
    git(REPO, "checkout", "-q", "main")
    with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("line1\nOURS\nline3\n")
    git(REPO, "commit", "-aq", "-m", "ours")
    r = gittolerate(REPO, "merge", "featb")
    assert "CONFLICT" in (r.stdout + r.stderr)


def ls_remote():
    return git(ORIGIN, "for-each-ref", "--format=%(refname)", "refs/heads")


def rec_dir(tag):
    rec = os.path.join(OUT, "recb-" + tag)
    robust_rm(rec)
    os.makedirs(rec, exist_ok=True)
    posix = REPO.replace("\\", "/")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": posix, "name": "shop-h6b", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, rec, args, timeout=200):
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    out = open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen([EXE] + args, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = p.wait(timeout=30)
    out.close()
    err.close()
    print("[rc=%s] %s" % (rc, tag), flush=True)
    return rc


def load(path):
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as fp:
        return json.load(fp)


def els(t):
    return (t or {}).get("elements", [])


def node_of(t, key):
    for e in els(t):
        if e.get("key") == key:
            return e
    return None


def has(t, key):
    e = node_of(t, key)
    return e is not None and e.get("rect") is not None


def tree(tag, rec, sp, at):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    rc = run(tag, rec, ["--tree", tp, "--snap", pp, "--size", "1440x900", "--script", sp, "--at", str(at)])
    return rc, load(tp)


def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:300]) if str(detail) else ""), flush=True)


OPEN_GIT = {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.6}
OPEN_LOG = {"t": 2.9, "type": "tap", "key": "git-tab-log", "wait_s": 1.6}
ESC = {"type": "key", "name": "Escape"}
# v2 harness fixes (same as hf6.py v4; the BEFORE exe shares these surfaces - commit.rs and
# the chord table are untouched by the hotfix): the banner link key is
# "local-opbanner-vcs-resolveConflicts" (kp=local, camelCase KEPT) and the app's Ctrl+T reads
# Mods::cmd, so scripts must send "cmd": true.
BANNER = "local-opbanner-vcs-resolveConflicts"
CT = {"t": 1.8, "type": "key", "name": "t", "cmd": True, "wait_s": 1.6}

seed()
seedconflict()

# (a) D-24 BEFORE: Esc on the conflicts card leaves it open
rec = rec_dir("a")
sp = script("ba-esc", [OPEN_GIT,
                       {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                       dict(ESC, t=5.6, wait_s=1.3)])
rc, t = tree("ba-esc", rec, sp, 6.9)
check("BEFORE D-24: conflicts card STILL OPEN after Escape (deviation shown)", rc == 0 and has(t, "conflicts-dialog"), rc)
gittolerate(REPO, "merge", "--abort")
git(REPO, "checkout", "-q", "main")
git(REPO, "branch", "-q", "-D", "featb")

# (b) D-72 BEFORE: Cancel on the confirm closes BOTH cards
rec = rec_dir("b")
sp = script("bb-cancel", [CT,
                          {"t": 2.8, "type": "tap", "key": "update-reset-remote", "wait_s": 1.2},
                          {"t": 4.4, "type": "tap", "key": "reset-up-cancel", "wait_s": 1.4}])
rc, t = tree("bb-cancel", rec, sp, 6.4)
check("BEFORE D-72: after Cancel BOTH update + confirm are gone (deviation shown)", rc == 0 and not has(t, "reset-upstream-dialog") and not has(t, "update-dialog"), [has(t, "reset-upstream-dialog"), has(t, "update-dialog")])

# (c) D-73 #1 BEFORE: balloon action deletes origin/beforeme with NO card
rec = rec_dir("c")
tip = git(REPO, "rev-parse", "main").strip()
git(REPO, "push", "-q", "origin", "%s:refs/heads/beforeme" % tip)
git(REPO, "fetch", "-q", "--prune", "origin")
with open(os.path.join(rec, "notifications.json"), "w", encoding="utf-8") as f:
    json.dump({"v": 1, "items": [{
        "id": 1, "key": "vcs.deleted.beforeme", "level": "info", "title": "Deleted branch beforeme",
        "body": None, "actions": [
            {"label": "Restore", "run": {"RestoreBranch": {"name": "beforeme", "tip": tip, "upstream": "origin/beforeme", "unmerged": False}}},
            {"label": "Delete Tracked Branch", "run": {"DeleteTrackedBranch": "origin/beforeme"}}],
        "time": int(time.time() * 1000), "read": True, "verbatim": False, "balloon": False,
        "sticky": False, "group": "vcs", "logged": True}]}, f)
sp = script("bc-act", [{"t": 1.8, "type": "tap", "key": "stripe-button-notifications", "wait_s": 2.0},
                       {"t": 3.7, "type": "tap", "key": "notif-entry-1-action-1", "wait_s": 2.0}])
rc, t = tree("bc-act", rec, sp, 6.0)
check("BEFORE D-73 #1: NO confirm card after the action", rc == 0 and not has(t, "delete-remote-dialog"), has(t, "delete-remote-dialog"))
ls = ls_remote()
check("BEFORE D-73 #1: the remote branch was deleted ANYWAY (bare origin bytes)", "refs/heads/beforeme" not in ls, ls.replace("\n", " "))

# (d) D-73 #2 BEFORE: held-branch delete -> raw lane, no card, git refuses
rec = rec_dir("d")
sp = script("bd-held", [OPEN_GIT, OPEN_LOG])
rc, t = tree("bd-probe", rec, sp, 5.2)
row_key = None
for e in els(t):
    k = e.get("key") or ""
    if k.startswith("log-branch-row-") and "held2" in (e.get("label") or ""):
        row_key = k
        break
if row_key:
    sp = script("bd-held2", [OPEN_GIT, OPEN_LOG,
                             {"t": 4.9, "type": "tap", "key": row_key, "wait_s": 0.5},
                             {"t": 5.7, "type": "tap", "button": "secondary", "key": row_key, "wait_s": 1.2},
                             {"t": 7.2, "type": "tap", "key": "log-branch-menu-delete", "wait_s": 3.0}])
    rc, t = tree("bd-held2", rec, sp, 11.0)
    check("BEFORE D-73 #2: NO held/worktree card, delete attempted directly", rc == 0 and not has(t, "delete-held-dialog") and "held2" in git(REPO, "branch", "--format=%(refname:short)"), has(t, "delete-held-dialog"))

alive_user = []
for pid in USER_PIDS:
    r = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid], capture_output=True, text=True)
    alive_user.append((pid, len([l for l in r.stdout.splitlines() if "gitrune" in l.lower()]) > 0))
check("HY user windows untouched", all(a for _, a in alive_user), alive_user)
alive_mine = 0
for pid in PIDS:
    r = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid], capture_output=True, text=True)
    if "gitrune" in r.stdout.lower():
        alive_mine += 1
check("HY spawned processes exited", alive_mine == 0, "%d alive of %d" % (alive_mine, len(PIDS)))

with open(os.path.join(OUT, "results-before.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("BEFORE TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
sys.exit(1 if fails else 0)
