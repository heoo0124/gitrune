# Hotfix-6 evidence driver: dialog deviations D-24 / D-72 / D-73 (v4).
# Discipline: fresh GITRUNE_RECENTS_DIR per GROUP; Popen + taskkill ONLY own PIDs
# (user windows 12384/12428/20240/24384 NEVER touched, no /IM kill); ASCII-only;
# demo = NEW clone %TEMP%\v5demo\shop-h6 (bare origin outside), 1440x900; results.json.
#
# v4 harness triage (finisher pass). The v3 run lost the A/B groups to targeting, not
# product behaviour - three causes, each proven with hf6-probe*.py on the SAME exe:
#   (1) stale banner key: the link is "<kp>-opbanner-vcs-resolveConflicts" - kp is "local"
#       on the Git window's default Local Changes tab (commit.rs:3218) and only the dots
#       become dashes, the camelCase id survives (conflict.rs:1828). v3 used
#       "commit-opbanner-vcs-resolve-conflicts": wrong prefix AND wrong case.
#   (2) ctrl vs cmd: app.rs:6593 reads ev.is_command('t') = Mods::cmd; rune's script
#       "ctrl": true sets PHYSICAL Control only (rune-el key_table.rs:332-343), so every
#       v3 Ctrl+T step did nothing. All chords now send "cmd": true.
#   (3) bare {"t":..,"wait_s":..} steps are TAPS at the stale pointer, and wait_s on a
#       keyed step is a pre-timeout (AwaitKey), not a settle delay; a miss is fatal (rc=2).
#       Flows therefore only tap keys proven to exist at that moment and let the dump's
#       `at` provide the settle; radio STATE asserts read the nested a11y states (the flat
#       elements dump has no checked field).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("HF6_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h6")
os.makedirs(OUT, exist_ok=True)
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
REPO = os.path.join(DEMO, "shop-h6")
WT = os.path.join(DEMO, "wt-held-h6")
ORIGIN = os.path.join(DEMO, "origin-h6.git")
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RESULTS = []
PIDS = []
USER_PIDS = [12384, 12428, 20240, 24384]
RECS = {}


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
    if os.path.exists(d):
        raise RuntimeError("cannot remove %s" % d)


def seed_repo():
    global BASE
    robust_rm(REPO)
    robust_rm(WT)
    robust_rm(ORIGIN)
    subprocess.run(["git", "init", "--bare", "-q", ORIGIN], check=True)
    shutil.copytree(os.path.join(DEMO, "shop"), REPO, ignore=shutil.ignore_patterns(".git"))
    with open(os.path.join(REPO, "notes.md"), "w", newline="\n", encoding="utf-8") as f:
        f.write("# notes\n")
    with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("line1\nline2\nline3\n")
    git(REPO, "init", "-q", "-b", "main")
    git(REPO, "config", "core.autocrlf", "false")
    git(REPO, "add", "-A")
    git(REPO, "commit", "-q", "-m", "base")
    BASE = git(REPO, "rev-parse", "HEAD").strip()
    git(REPO, "remote", "add", "origin", ORIGIN)
    git(REPO, "push", "-q", "-u", "origin", "main")  # origin/main == base
    # main ahead by 1 (the D-72 reset target sits one commit back).
    with open(os.path.join(REPO, "local-only.md"), "w", newline="\n", encoding="utf-8") as f:
        f.write("ahead\n")
    git(REPO, "add", "local-only.md")
    git(REPO, "commit", "-q", "-m", "local ahead")
    # remote-only branch for the BEFORE-run proof (deleted server-side without a card).
    git(REPO, "push", "-q", "origin", "%s:refs/heads/gone-forever" % BASE)
    # topic @ base, held by a DIRTY worktree -> non-force remove fails -> force card.
    git(REPO, "branch", "topic", BASE)
    git(REPO, "worktree", "add", "-q", WT.replace("\\", "/"), "topic")
    with open(os.path.join(WT, "dirt.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("dirty\n")


def ls_remote():
    return git(ORIGIN, "for-each-ref", "--format=%(refname)", "refs/heads")


def branch_list():
    return git(REPO, "branch", "--format=%(refname:short)")


def worktree_list():
    return git(REPO, "worktree", "list")


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    robust_rm(rec)
    os.makedirs(rec, exist_ok=True)
    posix = REPO.replace("\\", "/")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": posix, "name": "shop-h6", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    RECS[tag] = rec
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, rec, args, timeout=240):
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
        print("TIMEOUT-KILLED %s" % tag, flush=True)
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


def a11y_nodes(t):
    """The nested accessibility dump. Control STATE (checked/unchecked/selected) exists ONLY
    here - the flat elements dump carries key/label/rect but no checked field."""
    out = []

    def walk(n):
        if isinstance(n, dict):
            out.append(n)
            for c in n.get("children") or []:
                walk(c)
    walk((t or {}).get("accessibility"))
    return out


def states(t, key):
    for n in a11y_nodes(t):
        if n.get("key") == key:
            return n.get("states") or []
    return None


def has(t, key):
    e = node_of(t, key)
    return e is not None and e.get("rect") is not None


def order(t, *keys):
    return [e.get("key") for e in els(t) if e.get("key") in keys]


def tree(tag, rec, sp, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    args = ["--tree", tp, "--snap", pp, "--size", "1440x900", "--script", sp, "--at", str(at)]
    if extra:
        args += extra
    rc = run(tag, rec, args)
    return rc, load(tp)


def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:300]) if str(detail) else ""), flush=True)


OPEN_GIT = {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.6}
OPEN_LOG = {"t": 2.9, "type": "tap", "key": "git-tab-log", "wait_s": 1.6}
OPEN_NOTIF = {"t": 1.8, "type": "tap", "key": "stripe-button-notifications", "wait_s": 2.0}
ESC = {"type": "key", "name": "Escape"}
# The Git window opens on Local Changes (git_tab default, commit.rs:246) -> kp = "local".
BANNER = "local-opbanner-vcs-resolveConflicts"
# "cmd": true = the portable primary chord (Mods::cmd) that app.rs is_command() reads.
CT = {"t": 1.8, "type": "key", "name": "t", "cmd": True, "wait_s": 1.6}


def esc(t, w=1.2):
    return dict(ESC, t=t, wait_s=w)


# =============================================================================
seed_repo()
before_ls = ls_remote()
check("S0 origin holds gone-forever + pusher-absent + main", "refs/heads/gone-forever" in before_ls and "refs/heads/pusher" not in before_ls, before_ls.replace("\n", " "))
check("S0 worktree holds topic (dirty)", "wt-held-h6" in worktree_list() and "topic" in branch_list(), None)

# ---- A1-A3: D-24 conflicts dialog closes on Escape, reopen fine ---------------
rec = seed("a1")
git(REPO, "checkout", "-q", "-b", "feature", BASE)
with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
    f.write("line1\nTHEIRS\nline3\n")
git(REPO, "commit", "-aq", "-m", "theirs")
git(REPO, "checkout", "-q", "main")
with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
    f.write("line1\nOURS\nline3\n")
git(REPO, "commit", "-aq", "-m", "ours")
r = gittolerate(REPO, "merge", "feature")
check("S1 merge left the repo conflicted", "CONFLICT" in (r.stdout + r.stderr), (r.stdout + r.stderr).replace("\n", " ")[:180])

sp = script("a1-open", [OPEN_GIT, {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0}])
rc, t = tree("a1-open", rec, sp, 5.8)
check("A1 conflicts dialog mounted (scrim + card)", rc == 0 and has(t, "conflicts-dialog") and has(t, "conflicts-card"), rc)
check("A1 title verbatim Conflicts", (node_of(t, "conflicts-title") or {}).get("label") == "Conflicts", (node_of(t, "conflicts-title") or {}).get("label"))
check("A1 header verbatim 1 file with conflicts", (node_of(t, "cf-header") or {}).get("label") == "1 file with conflicts", (node_of(t, "cf-header") or {}).get("label"))
check("A1 list carries shared.txt", any("shared.txt" in (e.get("label") or "") for e in els(t) if (e.get("key") or "").startswith("conflicted-file-")), [e.get("key") for e in els(t) if (e.get("key") or "").startswith("conflicted-file-")][:4])
check("A1 app alive (git tab strip behind the scrim)", has(t, "git-tabs"), None)

sp = script("a2-esc", [OPEN_GIT,
                       {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                       esc(5.6)])
rc, t = tree("a2-esc", rec, sp, 7.4)
check("A2 Escape closed the conflicts card", rc == 0 and not has(t, "conflicts-dialog"), rc)
check("A2 app alive after Esc", has(t, "git-tabs"), None)
check("A2 merge still in progress (git fact: MERGE_HEAD exists)", os.path.exists(os.path.join(REPO, ".git", "MERGE_HEAD")), None)

sp = script("a3-reopen", [OPEN_GIT,
                          {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                          esc(5.6, 1.0),
                          {"t": 7.0, "type": "tap", "key": BANNER, "wait_s": 2.0}])
rc, t = tree("a3-reopen", rec, sp, 9.8)
check("A3 later reopen works after Esc", rc == 0 and has(t, "conflicts-dialog"), rc)

# ---- A4-A6: topmost-only ordering, dialogs card over the conflicts card -------
# dialogs::overlay pushes AFTER conflict::overlay (app.rs:11380 vs 11473), so the later-opened
# Update card paints on top - tree order is the proof (probe2 Q1 verified live).
sp = script("a4-stack", [OPEN_GIT,
                         {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                         dict(CT, t=5.2)])
rc, t = tree("a4-stack", rec, sp, 7.6)
check("A4 conflicts + update card both mounted, update ON TOP (later in layer)", rc == 0 and order(t, "conflicts-dialog", "update-dialog") == ["conflicts-dialog", "update-dialog"], order(t, "conflicts-dialog", "update-dialog"))

sp = script("a5-esctop", [OPEN_GIT,
                          {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                          dict(CT, t=5.2),
                          esc(7.0)])
rc, t = tree("a5-esctop", rec, sp, 9.0)
check("A5 Esc closed ONLY the topmost (update) card", rc == 0 and not has(t, "update-dialog") and has(t, "conflicts-dialog"), [has(t, "update-dialog"), has(t, "conflicts-dialog")])

sp = script("a6-escboth", [OPEN_GIT,
                           {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                           dict(CT, t=5.2),
                           esc(7.0, 0.9),
                           esc(8.4)])
rc, t = tree("a6-escboth", rec, sp, 10.4)
check("A6 second Esc closes the conflicts card too; app alive", rc == 0 and not has(t, "conflicts-dialog") and has(t, "git-tabs"), rc)

# ---- A7-A8: merge-editor confirm sub-card, Esc topmost-only -------------------
# The confirm only arms after a REAL decision (merge_cancel checks ed.modified()).
# merge-change-0-auto (plan_auto) resolves single-sided changes only - on a genuine
# content conflict it is a no-op (decisions stays 0), so v3's "-auto" pre-step proved
# nothing; accept-Yours is the decision the reference's confirmDialog guards (probe3 R2).
NEST = [OPEN_GIT,
        {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
        {"t": 5.5, "type": "tap", "key": "conflicted-file-0", "wait_s": 1.5},
        {"t": 7.2, "type": "tap", "key": "cf-merge", "wait_s": 3.0},
        {"t": 10.4, "type": "tap", "key": "merge-change-0-yours", "wait_s": 1.5},
        {"t": 12.1, "type": "tap", "key": "merge-cancel", "wait_s": 2.0}]
sp = script("a7-confirm", NEST)
rc, t = tree("a7-confirm", rec, sp, 14.6)
check("A7 merge editor opened (merge-host)", rc == 0 and has(t, "merge-host"), has(t, "merge-host"))
check("A7 sub-confirm mounted (merge-confirm-dialog)", has(t, "merge-confirm-dialog"), [e.get("key") for e in els(t) if "merge-confirm" in (e.get("key") or "")][:6])
check("A7 confirm texts verbatim (title/message/ok)", (node_of(t, "merge-confirm-title") or {}).get("label") == "Cancel Merge" and (node_of(t, "merge-confirm-message") or {}).get("label") == "Exit without applying the changes made in the result?" and (node_of(t, "merge-confirm-ok") or {}).get("label") == "Exit", [(node_of(t, "merge-confirm-title") or {}).get("label"), (node_of(t, "merge-confirm-ok") or {}).get("label")])
sp = script("a8-escone", NEST + [esc(14.8, 1.0), esc(16.2, 1.4)])
rc, t = tree("a8-escone", rec, sp, 18.6)
check("A8 Esc#1 closed the confirm; Esc#2 did NOT close the editor tab", rc == 0 and not has(t, "merge-confirm-dialog") and has(t, "merge-host"), [has(t, "merge-confirm-dialog"), has(t, "merge-host")])

gittolerate(REPO, "merge", "--abort")
git(REPO, "checkout", "-q", "main")
git(REPO, "branch", "-q", "-D", "feature")

# ---- B1-B6: D-72 reset-confirm OVER the Update card, Cancel returns -----------
rec = seed("b1")
sp = script("b1-update", [dict(CT)])
rc, t = tree("b1-update", rec, sp, 4.4)
check("B1 Ctrl+T opened the Update Project card", rc == 0 and has(t, "update-dialog"), rc)

sp = script("b2-confirm", [dict(CT),
                           {"t": 3.4, "type": "tap", "key": "update-rebase", "wait_s": 1.5},
                           {"t": 4.7, "type": "tap", "key": "update-reset-remote", "wait_s": 1.5}])
rc, t = tree("b2-confirm", rec, sp, 7.0)
check("B2 confirm OVER the update card: BOTH mounted, confirm on top", rc == 0 and order(t, "update-dialog", "reset-upstream-dialog") == ["update-dialog", "reset-upstream-dialog"], order(t, "update-dialog", "reset-upstream-dialog"))
check("B2 message verbatim (head/upstream)", (node_of(t, "reset-up-message") or {}).get("label") == "Do you want to reset local branch main to origin/main? Local commits will be dropped", (node_of(t, "reset-up-message") or {}).get("label"))
check("B2 update hint alive behind (origin/main)", "origin/main" in ((node_of(t, "update-hint") or {}).get("label") or ""), (node_of(t, "update-hint") or {}).get("label"))

# Baseline-relative, not a baked number: the A group left main with its own extra commit
# (v3's "ahead by 1" silently conflated the seed with the A-group state - harness drift).
ahead_pre = int(git(REPO, "rev-list", "--count", "origin/main..main").strip())
sp = script("b3-cancel", [dict(CT),
                          {"t": 3.4, "type": "tap", "key": "update-rebase", "wait_s": 1.5},
                          {"t": 4.7, "type": "tap", "key": "update-reset-remote", "wait_s": 1.5},
                          {"t": 6.1, "type": "tap", "key": "reset-up-cancel", "wait_s": 1.5}])
rc, t = tree("b3-cancel", rec, sp, 8.4)
check("B3 Cancel returned to the Update card (confirm gone, update up)", rc == 0 and not has(t, "reset-upstream-dialog") and has(t, "update-dialog"), [has(t, "reset-upstream-dialog"), has(t, "update-dialog")])
check("B3 field values retained: rebase radio still checked (a11y states)", "checked" in (states(t, "update-rebase") or []), states(t, "update-rebase"))
ahead = int(git(REPO, "rev-list", "--count", "origin/main..main").strip())
check("B3 Cancel performed NOTHING (main still ahead by %d = pre-card baseline)" % ahead_pre, ahead == ahead_pre, (ahead, ahead_pre))

sp = script("b4-esc", [dict(CT),
                       {"t": 3.4, "type": "tap", "key": "update-reset-remote", "wait_s": 1.5},
                       esc(5.0)])
rc, t = tree("b4-esc", rec, sp, 7.0)
check("B4 Escape #1 = Cancel: back on the update card", rc == 0 and has(t, "update-dialog") and not has(t, "reset-upstream-dialog"), [has(t, "update-dialog"), has(t, "reset-upstream-dialog")])

sp = script("b5-esc2", [dict(CT),
                        {"t": 3.4, "type": "tap", "key": "update-reset-remote", "wait_s": 1.5},
                        esc(5.0, 0.9),
                        esc(6.4)])
rc, t = tree("b5-esc2", rec, sp, 8.4)
check("B5 Escape #2 closes the Update card as well", rc == 0 and not has(t, "update-dialog") and not has(t, "reset-upstream-dialog"), rc)
check("B5 app alive after both Escapes", has(t, "git-tabs") or has(t, "workbench-frame"), None)

sp = script("b6-ok", [dict(CT),
                      {"t": 3.4, "type": "tap", "key": "update-reset-remote", "wait_s": 1.5},
                      {"t": 4.8, "type": "tap", "key": "reset-up-ok", "wait_s": 8.0}])
rc, t = tree("b6-ok", rec, sp, 13.6)
ahead = int(git(REPO, "rev-list", "--count", "origin/main..main").strip())
behind = int(git(REPO, "rev-list", "--count", "main..origin/main").strip())
check("B6 OK performs resetToUpstream (main == origin/main)", rc == 0 and ahead == 0 and behind == 0, (ahead, behind))
check("B6 no card left over after OK", not has(t, "update-dialog") and not has(t, "reset-upstream-dialog"), None)
# restore the ahead-by-1 seed for nothing else (B6 is the last B step).

# ---- C1-C6: D-73 #1 balloon Delete -> confirm card (never a silent push) -------
rec = seed("c1")
tip = git(REPO, "rev-parse", "main").strip()
with open(os.path.join(REPO, "pusher.md"), "w", newline="\n", encoding="utf-8") as f:
    f.write("p\n")
git(REPO, "checkout", "-q", "-b", "pusher")
git(REPO, "add", "pusher.md")
git(REPO, "commit", "-q", "-m", "pusher work")
git(REPO, "push", "-q", "-u", "origin", "pusher")
pusher_tip = git(REPO, "rev-parse", "pusher").strip()
git(REPO, "checkout", "-q", "main")
git(REPO, "branch", "-q", "-D", "pusher")  # the app-side delete is simulated by the seeded balloon
with open(os.path.join(rec, "notifications.json"), "w", encoding="utf-8") as f:
    json.dump({"v": 1, "items": [{
        "id": 1, "key": "vcs.deleted.pusher", "level": "info", "title": "Deleted branch pusher",
        "body": None, "actions": [
            {"label": "Restore", "run": {"RestoreBranch": {"name": "pusher", "tip": pusher_tip, "upstream": "origin/pusher", "unmerged": False}}},
            {"label": "Delete Tracked Branch", "run": {"DeleteTrackedBranch": "origin/pusher"}}],
        "time": int(time.time() * 1000), "read": True, "verbatim": False, "balloon": False,
        "sticky": False, "group": "vcs", "logged": True}]}, f)

sp = script("c2-history", [OPEN_NOTIF])
rc, t = tree("c2-history", rec, sp, 5.6)
act_key = "notif-entry-1-action-1"
check("C2 history row mounted with the two actions", rc == 0 and has(t, act_key), [e.get("key") for e in els(t) if (e.get("key") or "").startswith("notif-entry-")][:8])
check("C2 action 1 = Delete Tracked Branch", (node_of(t, act_key) or {}).get("label") == "Delete Tracked Branch", (node_of(t, act_key) or {}).get("label"))

ls0 = ls_remote()
sp = script("c3-card", [OPEN_NOTIF, {"t": 3.8, "type": "tap", "key": act_key, "wait_s": 2.0}])
rc, t = tree("c3-card", rec, sp, 6.4)
check("C3 D-73 #1: balloon action NOW mounts the confirm card", rc == 0 and has(t, "delete-remote-dialog"), [has(t, "delete-remote-dialog"), has(t, "delete-remote-dialog-scrim")])
check("C3 title verbatim Delete Remote Branch", (node_of(t, "delete-remote-dialog-title") or {}).get("label") == "Delete Remote Branch", (node_of(t, "delete-remote-dialog-title") or {}).get("label"))
check("C3 message verbatim (shortRemoteName)", (node_of(t, "delremote-message") or {}).get("label") == "Delete branch 'pusher' on the remote? The remote-tracking branch 'origin/pusher' is removed as well.", (node_of(t, "delremote-message") or {}).get("label"))
check("C3 buttons Delete/Cancel", (node_of(t, "delremote-ok") or {}).get("label") == "Delete" and (node_of(t, "delremote-cancel") or {}).get("label") == "Cancel", [(node_of(t, "delremote-ok") or {}).get("label"), (node_of(t, "delremote-cancel") or {}).get("label")])
check("C3 NOTHING ran yet (origin bytes intact)", ls_remote() == ls0, ls_remote().replace("\n", " "))

sp = script("c4-cancel", [OPEN_NOTIF,
                          {"t": 3.8, "type": "tap", "key": act_key, "wait_s": 2.0},
                          {"t": 6.0, "type": "tap", "key": "delremote-cancel", "wait_s": 2.0}])
rc, t = tree("c4-cancel", rec, sp, 8.6)
check("C4 Cancel closes the card, origin intact", rc == 0 and not has(t, "delete-remote-dialog") and ls_remote() == ls0, ls_remote().replace("\n", " "))

sp = script("c5-esc", [OPEN_NOTIF,
                       {"t": 3.8, "type": "tap", "key": act_key, "wait_s": 2.0},
                       esc(6.0)])
rc, t = tree("c5-esc", rec, sp, 8.2)
check("C5 Escape closes the card too (D-24 consistency), origin intact", rc == 0 and not has(t, "delete-remote-dialog") and ls_remote() == ls0, rc)

sp = script("c6-ok", [OPEN_NOTIF,
                      {"t": 3.8, "type": "tap", "key": act_key, "wait_s": 2.0},
                      {"t": 6.0, "type": "tap", "key": "delremote-ok", "wait_s": 12.0}])
rc, t = tree("c6-ok", rec, sp, 17.0)
ls1 = ls_remote()
check("C6 OK deletes origin/pusher (bare origin bytes: gone-forever + main only)", "refs/heads/pusher" not in ls1 and "refs/heads/gone-forever" in ls1, ls1.replace("\n", " "))
check("C6 card closed after OK", not has(t, "delete-remote-dialog"), None)

# ---- D1-D4: D-73 #2 worktree-held branch -> force-confirm chain ---------------
rec = seed("d1")
sp = script("d1-probe", [OPEN_GIT, OPEN_LOG])
rc, t = tree("d1-probe", rec, sp, 5.6)
row_key = None
# log-branch-row-{i} indices INCLUDE group nodes (probe1 P4: HEAD/Local/Remote/Tags) -
# locate the row by its a11y label, never by a baked index.
for e in els(t):
    k = e.get("key") or ""
    if k.startswith("log-branch-row-") and (e.get("label") or "").strip() == "topic":
        row_key = k
        break
check("D1 log pane row for topic found", row_key is not None, [e.get("key") for e in els(t) if (e.get("key") or "").startswith("log-branch-row-")][:10])

DNEST = [OPEN_GIT, OPEN_LOG,
         {"t": 5.0, "type": "tap", "key": row_key, "wait_s": 2.0},
         {"t": 6.4, "type": "tap", "button": "secondary", "key": row_key, "wait_s": 2.0},
         {"t": 8.2, "type": "tap", "key": "log-branch-menu-delete", "wait_s": 2.0}]
if row_key is None:  # never send a null key at the parser: declare the group dead honestly
    for nm in ("D2 branch menu mounted (log-branch-menu-delete)",
               "D3 D-73 #2: held branch Delete mounts the card",
               "D3 message verbatim (name + worktree path, two lines)",
               "D3 title Delete Branch, ok Delete",
               "D3 nothing ran yet (topic + worktree intact)",
               "D4 Cancel leaves everything untouched",
               "D5 dirty folder -> the verbatim force card appears (wt-force-dialog)",
               "D5 force message ends with the verbatim anyway question",
               "D5 chain mid-flight: topic still exists",
               "D6 force OK -> worktree removed + topic deleted (chain)",
               "D6 sanity: main worktree still listed",
               "D6 cards all closed after the chain",
               "D6 deleted-branch balloon posted (Deleted branch topic)"):
        check(nm, False, "SKIPPED: no topic row in the log pane")
    DNEST = []
sp = script("d2-menu", [OPEN_GIT, OPEN_LOG,
                        {"t": 5.0, "type": "tap", "key": row_key, "wait_s": 2.0},
                        {"t": 6.4, "type": "tap", "button": "secondary", "key": row_key, "wait_s": 2.0}])
rc, t = tree("d2-menu", rec, sp, 8.6)
check("D2 branch menu mounted (log-branch-menu-delete)", rc == 0 and has(t, "log-branch-menu-delete"), [e.get("key") for e in els(t) if "log-branch-menu" in (e.get("key") or "")][:8])

sp = script("d3-held", DNEST)
rc, t = tree("d3-held", rec, sp, 10.6)
check("D3 D-73 #2: held branch Delete mounts the card", rc == 0 and has(t, "delete-held-dialog"), [has(t, "delete-held-dialog"), has(t, "delheld-message")])
msg = (node_of(t, "delheld-message") or {}).get("label") or ""
wtpos = WT.replace("\\", "/")
check("D3 message verbatim (name + worktree path, two lines)", msg == "Branch 'topic' is checked out in the worktree at %s.\nDelete the worktree and the branch? Its folder is deleted." % wtpos, msg.replace("\n", "\\n")[:200])
check("D3 title Delete Branch, ok Delete", (node_of(t, "delete-held-dialog-title") or {}).get("label") == "Delete Branch" and (node_of(t, "delheld-ok") or {}).get("label") == "Delete", None)
check("D3 nothing ran yet (topic + worktree intact)", "topic" in branch_list() and "wt-held-h6" in worktree_list(), None)

sp = script("d4-cancel", DNEST + [{"t": 10.4, "type": "tap", "key": "delheld-cancel", "wait_s": 2.0}])
rc, t = tree("d4-cancel", rec, sp, 12.6)
check("D4 Cancel leaves everything untouched", rc == 0 and not has(t, "delete-held-dialog") and "topic" in branch_list() and "wt-held-h6" in worktree_list(), None)

sp = script("d5-ok", DNEST + [{"t": 10.4, "type": "tap", "key": "delheld-ok", "wait_s": 10.0}])
rc, t = tree("d5-force", rec, sp, 16.0)
check("D5 dirty folder -> the verbatim force card appears (wt-force-dialog)", rc == 0 and has(t, "wt-force-dialog"), [has(t, "wt-force-dialog"), has(t, "wt-force-dialog-message")])
fmsg = (node_of(t, "wt-force-dialog-message") or {}).get("label") or ""
check("D5 force message ends with the verbatim anyway question", fmsg.endswith("Remove it anyway, discarding its changes?"), fmsg.replace("\n", "\\n")[:200])
check("D5 chain mid-flight: topic still exists", "topic" in branch_list(), None)


def reseed_held():
    # d5's force card was open when that process exited; nothing changed on disk, but be
    # paranoid (and re-arm after any partial success) so d6 starts from the same seed.
    robust_rm(WT)
    gittolerate(REPO, "worktree", "prune")
    if "topic" not in branch_list():
        git(REPO, "branch", "topic", BASE)
    git(REPO, "worktree", "add", "-q", WT.replace("\\", "/"), "topic")
    with open(os.path.join(WT, "dirt.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("dirty\n")


reseed_held()
check("D5r reseed: topic held again", "topic" in branch_list() and "wt-held-h6" in worktree_list(), None)

sp = script("d6-forexc-ok", DNEST + [
    {"t": 10.4, "type": "tap", "key": "delheld-ok", "wait_s": 10.0},
    {"t": 14.5, "type": "tap", "key": "wt-force-dialog-ok", "wait_s": 12.0}])
# Dump 6.5 s after the force OK: the chain (remove --force + branch -D) lands ~1-3 s, and an
# info balloon FADES at 10 s - v3's at=27.0 was past the fade window (harness timing, not
# a missing notice; the persisted history is the durable second proof).
rc, t = tree("d6-done", rec, sp, 21.0)
check("D6 force OK -> worktree removed + topic deleted (chain)", rc == 0 and "topic" not in branch_list() and "wt-held-h6" not in worktree_list(), ("topic in list: %s" % ("topic" in branch_list()), worktree_list().replace("\n", " | ")[:180]))
check("D6 sanity: main worktree still listed", REPO.replace("\\", "/").lower() in worktree_list().lower(), worktree_list().replace("\n", " | ")[:180])
check("D6 cards all closed after the chain", not has(t, "delete-held-dialog") and not has(t, "wt-force-dialog"), None)
balloon_live = any("Deleted branch topic" in (e.get("label") or "") for e in els(t))
hist = load(os.path.join(RECS["d1"], "notifications.json")) or {}
hist_titles = [i.get("title") for i in hist.get("items", [])]
check("D6 deleted-branch notice posted (balloon in dump OR persisted history)", balloon_live or any(tt == "Deleted branch topic" for tt in hist_titles), ("balloon_live=%s" % balloon_live, hist_titles[:6]))

# ---- E: regression - conflicts reopen after the whole gauntlet ----------------
rec = seed("e1")
git(REPO, "checkout", "-q", "-b", "feature2", BASE)
with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
    f.write("line1\nTHEIRS2\nline3\n")
git(REPO, "commit", "-aq", "-m", "theirs2")
git(REPO, "checkout", "-q", "main")
with open(os.path.join(REPO, "shared.txt"), "w", newline="\n", encoding="utf-8") as f:
    f.write("line1\nOURS2\nline3\n")
git(REPO, "commit", "-aq", "-m", "ours2")
gittolerate(REPO, "merge", "feature2")
sp = script("e1-reopen", [OPEN_GIT,
                          {"t": 3.2, "type": "tap", "key": BANNER, "wait_s": 2.0},
                          esc(5.6, 0.9),
                          {"t": 7.0, "type": "tap", "key": BANNER, "wait_s": 2.0}])
rc, t = tree("e1-reopen", rec, sp, 9.8)
check("E1 conflicts dialog reopen after Esc still fine (post-gauntlet)", rc == 0 and has(t, "conflicts-dialog"), rc)
gittolerate(REPO, "merge", "--abort")
git(REPO, "checkout", "-q", "main")
git(REPO, "branch", "-q", "-D", "feature2")

# ---- HY: hygiene ---------------------------------------------------------------
alive_user = []
for pid in USER_PIDS:
    r = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid], capture_output=True, text=True)
    alive_user.append((pid, len([l for l in r.stdout.splitlines() if "gitrune" in l.lower()]) > 0))
check("HY user windows 12384/12428/20240/24384 untouched (alive)", all(a for _, a in alive_user), alive_user)
alive_mine = 0
for pid in PIDS:
    r = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid], capture_output=True, text=True)
    if "gitrune" in r.stdout.lower():
        alive_mine += 1
check("HY all my spawned processes exited", alive_mine == 0, "%d alive of %d" % (alive_mine, len(PIDS)))

with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
sys.exit(1 if fails else 0)
