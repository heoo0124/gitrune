# Hotfix-3b evidence driver: branches popup reference-shape (groups/recents/favorites/gear/search/tags).
# Discipline: fresh GITRUNE_RECENTS_DIR per run; Popen + taskkill ONLY own PIDs (user windows exist);
# demo repo = COPY %TEMP%\v5demo\shop-h3b (original shop untouched); 1440x900; ASCII-only.
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h3b")
os.makedirs(OUT, exist_ok=True)
SRC = os.path.join(os.environ["TEMP"], "v5demo", "shop")
REPO = os.path.join(os.environ["TEMP"], "v5demo", "shop-h3b")
ORIGIN = os.path.join(os.environ["TEMP"], "v5demo", "origin-h3b.git")
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RESULTS = []
PIDS = []


def git(repo, *args):
    r = subprocess.run(["git", "-C", repo] + GITARGS + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def robust_rm(d):
    # git sets pack files READ-ONLY: shutil.rmtree (even ignore_errors) cannot clear the
    # bit; cmd rd /s /q can (run3/run4 failure). Retries around AV flake (lessons 4.5/4.10).
    for _ in range(10):
        if not os.path.exists(d):
            return
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", d], capture_output=True)
        time.sleep(0.4)
    if os.path.exists(d):
        raise RuntimeError("cannot remove %s" % d)

def make_repo():
    # Fresh COPY of the demo shop (main/dev) so a checkout cannot dirty the user-visible repo.
    robust_rm(REPO)
    robust_rm(ORIGIN)
    shutil.copytree(SRC, REPO, ignore=shutil.ignore_patterns(".git"))
    with open(os.path.join(REPO, "notes.md"), "w", newline="\n", encoding="utf-8") as f:
        f.write("# notes\n")
    git(REPO, "init", "-q", "-b", "main")
    git(REPO, "config", "core.autocrlf", "false")
    git(REPO, "add", "-A")
    git(REPO, "commit", "-q", "-m", "base copy")
    git(REPO, "branch", "dev")
    git(REPO, "branch", "feat/login")
    git(REPO, "branch", "feat/ui")
    git(REPO, "branch", "fix/crash")
    git(REPO, "checkout", "-q", "dev")
    with open(os.path.join(REPO, "dev.txt"), "w", newline="\n", encoding="utf-8") as f:
        f.write("dev work\n")
    git(REPO, "add", "-A")
    git(REPO, "commit", "-q", "-m", "dev commit")
    git(REPO, "checkout", "-q", "main")
    git(REPO, "tag", "v1.0")
    git(REPO, "tag", "v2.0")
    # bare origin + pushed branch so a Remote group exists
    git(".", "init", "-q", "--bare", ORIGIN) if False else subprocess.run(
        ["git", "init", "-q", "--bare", ORIGIN], check=True)
    git(REPO, "remote", "add", "origin", ORIGIN.replace("\\", "/"))
    git(REPO, "push", "-q", "-u", "origin", "dev")
    git(REPO, "fetch", "-q", "origin")


def seed(tag, extra=None):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    posix = REPO.replace("\\", "/")
    rows = [{"path": posix, "name": "shop-h3b", "openedAtMs": time.time() * 1000, "branch": "main"}]
    if extra:
        rows = extra(rows)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump(rows, f)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(tag, rec, args, timeout=170):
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


def rect_of(t, key):
    for e in els(t):
        if e.get("key") == key and e.get("rect"):
            return e["rect"]
    return None


def a11y_nodes(t):
    out = []
    def walk(n):
        if isinstance(n, dict):
            out.append(n)
            for c in n.get("children") or []:
                walk(c)
    walk((t or {}).get("accessibility"))
    return out


def node(t, name=None, key=None):
    for n in a11y_nodes(t):
        if key is not None and n.get("key") == key:
            return n
        if name is not None and n.get("name") == name and n.get("role") in (
                "button", "option", "list", "listitem", "menuitem", "menu item", "menuitemcheckbox",
                "text-field", "text input", "entry", "img", "heading", "group", "separator", "list-box", "list-box-option"):
            return n
    return None


def names(t):
    return [n.get("name") for n in a11y_nodes(t) if n.get("name")]


def blob(rec):
    p = os.path.join(rec, "branches-popup.json")
    return load(p) if os.path.exists(p) else None


def put_blob(rec, recent=None, fav=None, opts=None):
    import io
    proj = REPO.replace(chr(92), "/")
    body = {"projects": {proj: {"recentBranches": recent or [], "favoriteBranches": fav,
                           "options": opts or {"groupByPrefix": True, "showRecent": True, "showTags": True}}}}
    with open(os.path.join(rec, "branches-popup.json"), "w", encoding="utf-8") as f:
        json.dump(body, f)

def blob_for(rec):
    b = blob(rec)
    if not b:
        return None
    projects = b.get("projects") or {}
    return next(iter(projects.values()), None)


def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:300]) if str(detail) else ""), flush=True)


def tree(tag, rec, sp, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    args = ["--tree", tp, "--snap", pp, "--size", "1440x900", "--script", sp, "--at", str(at)]
    if extra:
        args += extra
    rc = run(tag, rec, args)
    return rc, load(tp)


def op(t, key):
    for n in a11y_nodes(t):
        if n.get("key") == key:
            return n
    return None

def text_of(t, key):
    for e in els(t):
        if e.get("key") == key:
            return e.get("text") or e.get("name") or e.get("label")
    n = op(t, key)
    return (n or {}).get("name")


make_repo()

# ---- E1: popup open -- search input + groups Recent/Local/Remote/Tags verbatim in order ----
# (Recent seeded with dev: reference renders only NON-EMPTY groups, so a fully populated
# popup needs one recent; the full-verbatim-shape shot below, fresh-store defaults in E1b)
rec = seed("e1")
put_blob(rec, recent=["dev"])
sp = script("e1", [{"t": 0.6, "focus_key": "workbench-frame"}])
rc, t = tree("e1", rec, sp, 2.4, ["--evidence-action", "vcs.branches"])
check("E1 rc==0", rc == 0, rc)
sr = rect_of(t, "branch-search")
check("E1 search field mounted w/ real rect", sr and sr[2] > 150 and sr[3] > 12, sr)
hdrs = ["branch-grp-recent", "branch-grp-local", "branch-grp-remote", "branch-grp-tags"]
present = [k for k in hdrs if rect_of(t, k)]
check("E1 four group headers present (no counts)", present == hdrs, present)
ys = [rect_of(t, k)[1] for k in hdrs if rect_of(t, k)]
check("E1 header order Recent<Local<Remote<Tags", ys == sorted(ys) and len(ys) == 4, ys)
check("E1 header labels verbatim", [text_of(t, k) for k in hdrs] == ["Recent", "Local", "Remote", "Tags"], [text_of(t, k) for k in hdrs])
a0 = rect_of(t, "branch-action-vcs.update")
check("E1 actions mounted", a0 is not None, a0)
check("E1 search above actions", bool(sr and a0) and sr[1] < a0[1], (sr, a0))
check("E1 actions above first group", bool(a0 and ys) and a0[1] < ys[0], (a0, ys))
g_st = lambda k: ((op(t, k) or {}).get("states") or [])
check("E1 Recent expanded a11y", "expanded" in g_st("branch-grp-recent"), g_st("branch-grp-recent"))
check("E1 Remote collapsed a11y", "collapsed" in g_st("branch-grp-remote"), g_st("branch-grp-remote"))
check("E1 Tags collapsed a11y", "collapsed" in g_st("branch-grp-tags"), g_st("branch-grp-tags"))
check("E1 recent dev listed under Recent", rect_of(t, "branch-row-recent-dev") is not None, rect_of(t, "branch-row-recent-dev"))
check("E1 Local collapsed while Recent shows: no local rows", rect_of(t, "branch-row-local-main") is None, rect_of(t, "branch-row-local-main"))
check("E1 remote row hidden while collapsed", rect_of(t, "branch-row-remote-origin-dev") is None, rect_of(t, "branch-row-remote-origin-dev"))
check("E1 tag rows hidden while collapsed", rect_of(t, "branch-tag-v1.0") is None, rect_of(t, "branch-tag-v1.0"))

# ---- E1b: fresh store (no recents) -> Recent DROPPED, Local opens with current first ----
rec1b = seed("e1b")
sp = script("e1b", [{"t": 0.6, "focus_key": "workbench-frame"}])
rc, t = tree("e1b", rec1b, sp, 2.4, ["--evidence-action", "vcs.branches"])
check("E1b rc==0", rc == 0, rc)
check("E1b no Recent group with empty store", rect_of(t, "branch-grp-recent") is None, rect_of(t, "branch-grp-recent"))
check("E1b Local OPEN by default (main row)", rect_of(t, "branch-row-local-main") is not None, rect_of(t, "branch-row-local-main"))
check("E1b main marked current", op(t, "branch-current-local-main") is not None or "current" in names(t), op(t, "branch-current-local-main"))
ft = rect_of(t, "branch-grp-folder-local-feat")
fx = rect_of(t, "branch-grp-folder-local-fix")
check("E1b feat + fix folder rows (groupByPrefix ON)", ft and fx, (ft, fx))
check("E1b folders alphabetical feat<fix", bool(ft and fx) and ft[1] < fx[1], (ft, fx))
check("E1b folder children hidden at rest", rect_of(t, "branch-row-local-feat-login") is None, rect_of(t, "branch-row-local-feat-login"))
dev = rect_of(t, "branch-row-local-dev")
check("E1b no favorites stored: dev ranks AFTER folders (branches.ts byRank: pinned leaves, folders, rest)", bool(ft and dev) and ft[1] < dev[1], (ft, dev))
main = rect_of(t, "branch-row-local-main")
check("E1b current first above folder", bool(main and ft) and main[1] < ft[1], (main, ft))
lst = op(t, "branches-list") or {}
mnu = op(t, "branches-popup-menu") or {}
check("E1 aria: list 'Branches' + popup 'Git Branches'", lst.get("name") == "Branches" and mnu.get("name") == "Git Branches",
      (lst.get("role"), lst.get("name"), mnu.get("role"), mnu.get("name")))
inpt = op(t, "input") or {}
check("E1 search input aria/placeholder verbatim", inpt.get("name") == "Search branches and actions" and inpt.get("placeholder") == "Search branches and actions", (inpt.get("name"), inpt.get("placeholder")))

# ---- E2: type in search -> filters live (tap-to-focus first per schema rules) ----
rec = seed("e2")
sp = script("e2", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-search", "wait_s": 1.0},
    {"t": 2.8, "type": "type", "text": "login", "wait_s": 1.4},
])
rc, t = tree("e2", rec, sp, 4.8, ["--evidence-action", "vcs.branches"])
check("E2 rc==0", rc == 0, rc)
check("E2 login row survives", rect_of(t, "branch-row-local-feat-login") is not None, rect_of(t, "branch-row-local-feat-login"))
check("E2 unrelated rows gone", rect_of(t, "branch-row-local-dev") is None and rect_of(t, "branch-grp-folder-local-fix") is None, (rect_of(t, "branch-row-local-dev"), rect_of(t, "branch-grp-folder-local-fix")))
check("E2 folder header stays (query force-opens it, children shown)", rect_of(t, "branch-grp-folder-local-feat") is not None and rect_of(t, "branch-row-local-feat-login") is not None, rect_of(t, "branch-grp-folder-local-feat"))
check("E2 Recent group dropped under query", rect_of(t, "branch-grp-recent") is None, rect_of(t, "branch-grp-recent"))

rec = seed("e2b")
sp = script("e2b", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-search", "wait_s": 1.0},
    {"t": 2.8, "type": "type", "text": "zzzq", "wait_s": 1.4},
])
rc, t = tree("e2b", rec, sp, 4.8, ["--evidence-action", "vcs.branches"])
check("E2b rc==0", rc == 0, rc)
check("E2b empty text verbatim", text_of(t, "branch-empty") == "No matching branches", text_of(t, "branch-empty"))
check("E2b no branch rows under junk query", all(rect_of(t, k) is None for k in ["branch-row-local-main", "branch-row-local-dev", "branch-row-local-feat-login"]), "")

# ---- E3: click feat folder -> expands children; click again -> collapse ----
rec = seed("e3")
sp = script("e3", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-grp-folder-local-feat", "wait_s": 1.2},
])
rc, t = tree("e3", rec, sp, 3.6, ["--evidence-action", "vcs.branches"])
check("E3 rc==0", rc == 0, rc)
f1 = rect_of(t, "branch-row-local-feat-login")
f2 = rect_of(t, "branch-row-local-feat-ui")
check("E3 children after expand", bool(f1 and f2), (f1, f2))
check("E3 children order login<ui", bool(f1 and f2) and f1[1] < f2[1], (f1, f2))
check("E3 folder expanded a11y", "expanded" in ((op(t, "branch-grp-folder-local-feat") or {}).get("states") or []), (op(t, "branch-grp-folder-local-feat") or {}).get("states"))
sp = script("e3b", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-grp-folder-local-feat", "wait_s": 1.0},
    {"t": 2.8, "type": "tap", "key": "branch-grp-folder-local-feat", "wait_s": 1.2},
])
rc, t = tree("e3b", rec, sp, 4.8, ["--evidence-action", "vcs.branches"])
check("E3b rc==0", rc == 0, rc)
check("E3b collapse hides children again", rect_of(t, "branch-row-local-feat-login") is None, rect_of(t, "branch-row-local-feat-login"))
check("E3b back to collapsed a11y", "collapsed" in ((op(t, "branch-grp-folder-local-feat") or {}).get("states") or []), (op(t, "branch-grp-folder-local-feat") or {}).get("states"))

# ---- E4: star toggle on dev persists + fresh process favorite + sort ----
rec = seed("e4")
sp = script("e4", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.8, "type": "tap", "key": "branch-star-local-dev", "wait_s": 1.4},
])
rc, t = tree("e4", rec, sp, 3.8, ["--evidence-action", "vcs.branches"])
check("E4 rc==0", rc == 0, rc)
b = blob_for(rec)
check("E4 blob: favoriteBranches seeded defaults + dev", b and b.get("favoriteBranches") == ["main", "dev"], b)
check("E4 star checked a11y", "checked" in ((op(t, "branch-star-local-dev") or {}).get("states") or []), (op(t, "branch-star-local-dev") or {}).get("states"))
head = git(REPO, "branch", "--show-current").strip()
check("E4 star tap did NOT checkout", head == "main", head)
order = []
for k in ("branch-row-local-main", "branch-row-local-dev", "branch-grp-folder-local-feat", "branch-grp-folder-local-fix"):
    r = rect_of(t, k)
    if r:
        order.append((k, r[1]))
check("E4 order current->favorite->folders", len(order) == 4 and order[1][0] == "branch-row-local-dev" and order[1][1] < order[2][1], order)
sp = script("e4b", [{"t": 0.6, "focus_key": "workbench-frame"}])
rc, t2 = tree("e4b", rec, sp, 2.4, ["--evidence-action", "vcs.branches"])
check("E4b rc==0 fresh process", rc == 0, rc)
check("E4b favorite persisted checked", "checked" in ((op(t2, "branch-star-local-dev") or {}).get("states") or []), (op(t2, "branch-star-local-dev") or {}).get("states"))
m2 = rect_of(t2, "branch-row-local-main")
d2 = rect_of(t2, "branch-row-local-dev")
check("E4b rerun current->favorite order", bool(m2 and d2) and m2[1] < d2[1], (m2, d2))

# ---- E5: checkout feat/ui via row -> git bytes + Recent on reopen + cap ----
rec = seed("e5")
sp = script("e5", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-grp-folder-local-feat", "wait_s": 1.0},
    {"t": 2.8, "type": "tap", "key": "branch-row-local-feat-ui", "wait_s": 2.6},
])
rc, t = tree("e5", rec, sp, 6.4, ["--evidence-action", "vcs.branches"])
check("E5 rc==0", rc == 0, rc)
head = git(REPO, "branch", "--show-current").strip()
check("E5 git --show-current == feat/ui", head == "feat/ui", head)
b = blob_for(rec)
check("E5 store recentBranches [feat/ui, main]", b and b.get("recentBranches") == ["feat/ui", "main"], b)
sp = script("e5b", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 2.2, "type": "tap", "key": "branch-grp-local", "wait_s": 1.4},
])
rc, t2 = tree("e5b", rec, sp, 4.4, ["--evidence-action", "vcs.branches"])
check("E5b reopen Recent lists previous main (current feat/ui excluded)", rect_of(t2, "branch-row-recent-main") is not None and rect_of(t2, "branch-row-recent-feat-ui") is None, rect_of(t2, "branch-row-recent-main"))
check("E5b Local open: feat/ui row marked current", op(t2, "branch-current-local-feat-ui") is not None, op(t2, "branch-current-local-feat-ui"))

git(REPO, "checkout", "-q", "main")
rec = seed("e5c")
names7 = ["fix/crash", "feat/login", "feat/ui", "dev", "b5", "b4", "b3"]
put_blob(rec, recent=names7)
sp = script("e5c", [{"t": 0.6, "focus_key": "workbench-frame"}])
rc, t = tree("e5c", rec, sp, 2.4, ["--evidence-action", "vcs.branches"])
shown = [k for k in ("branch-row-recent-fix-crash", "branch-row-recent-feat-login", "branch-row-recent-feat-ui", "branch-row-recent-dev") if rect_of(t, k)]
check("E5c 4 existing recents listed, missing refs dropped", len(shown) == 4, shown)

# ---- E6: gear options rows verbatim + checked; Show Tags off -> disappears + persists ----
rec = seed("e6")
sp = script("e6", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-gear", "wait_s": 1.2},
])
rc, t = tree("e6", rec, sp, 3.4, ["--evidence-action", "vcs.branches"])
check("E6 rc==0", rc == 0, rc)
labels = [text_of(t, k) for k in ("branch-opt-group-prefix", "branch-opt-show-recent", "branch-opt-show-tags")]
check("E6 option rows verbatim", labels == ["Group by Prefix", "Show Recent Branches", "Show Tags"], labels)
st_all = [(k, ((op(t, k) or {}).get("states") or [])) for k in ("branch-opt-group-prefix", "branch-opt-show-recent", "branch-opt-show-tags")]
check("E6 all three checked", all("checked" in s for _, s in st_all), st_all)
sp = script("e6b", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-gear", "wait_s": 1.0},
    {"t": 2.8, "type": "tap", "key": "branch-opt-show-tags", "wait_s": 1.4},
])
rc, t = tree("e6b", rec, sp, 4.8, ["--evidence-action", "vcs.branches"])
check("E6b rc==0", rc == 0, rc)
check("E6b Tags header gone after off", rect_of(t, "branch-grp-tags") is None, rect_of(t, "branch-grp-tags"))
b = blob_for(rec)
check("E6b blob showTags=false", b and b.get("options", {}).get("showTags") is False, b)
sp = script("e6c", [{"t": 0.6, "focus_key": "workbench-frame"}])
rc, t = tree("e6c", rec, sp, 2.4, ["--evidence-action", "vcs.branches"])
check("E6c fresh process still Tags-off", rect_of(t, "branch-grp-tags") is None, rect_of(t, "branch-grp-tags"))

# ---- E7: tags numeric order + tag row = detached checkout, no recent ----
rec = seed("e7")
sp = script("e7", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-grp-tags", "wait_s": 1.2},
])
rc, t = tree("e7", rec, sp, 3.4, ["--evidence-action", "vcs.branches"])
check("E7 rc==0", rc == 0, rc)
v2 = rect_of(t, "branch-tag-v2.0")
v1 = rect_of(t, "branch-tag-v1.0")
check("E7 v2.0 above v1.0 (numeric newest first)", bool(v2 and v1) and v2[1] < v1[1], (v2, v1))
sp = script("e7b", [
    {"t": 0.6, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "tap", "key": "branch-grp-tags", "wait_s": 1.0},
    {"t": 2.8, "type": "tap", "key": "branch-tag-v1.0", "wait_s": 2.6},
])
rc, t = tree("e7b", rec, sp, 6.2, ["--evidence-action", "vcs.branches"])
check("E7b rc==0", rc == 0, rc)
head = git(REPO, "branch", "--show-current").strip()
sha = git(REPO, "rev-parse", "--short", "HEAD").strip()
tagfull = git(REPO, "rev-list", "-n", "1", "v1.0").strip()
check("E7b tag tap = detached at v1.0", head == "" and tagfull.startswith(sha), (head, sha, tagfull[:7]))
b = blob_for(rec)
check("E7b detached recorded NO recent", b is None or not (b or {}).get("recentBranches"), b)
git(REPO, "checkout", "-q", "main")

# ---- E8: hotfix-3a regressions on THIS build (named stripe + gap dbl-click + mid drag) ----
rec = seed("e8")
sp = script("e8", [
    {"t": 1.4, "type": "wheel", "key": "settings-body", "dy": -420, "wait_s": 0.8},
    {"t": 2.4, "type": "tap", "key": "set-tw-names", "wait_s": 1.2},
    {"t": 4.2, "type": "tap", "key": "settings-ok", "wait_s": 1.6},
])
rc, t = tree("e8", rec, sp, 6.6, ["--evidence-action", "toolwindow.git", "--evidence-action", "file.settings"])
sl = rect_of(t, "stripe-left")
check("E8a named stripe regression 60 + labels", rc == 0 and bool(sl) and sl[2] == 60.0 and rect_of(t, "stripe-label-project") is not None, (rc, sl))
rec8 = seed("e8b")  # icons-only default geometry for the gap regression (283 = gap col in 34px stripe layout)
sp = script("e8b", [{"t": 2.0, "type": "double-click", "x": 283.0, "y": 450.0, "wait_s": 1.6}])
rc, t = tree("e8b", rec8, sp, 4.4)
check("E8b gap dbl-click collapse regression", rc == 0 and rect_of(t, "side-left") is None and rect_of(t, "gap-left") is not None, (rc, rect_of(t, "side-left"), rect_of(t, "gap-left")))
sp = script("e8c", [{"t": 2.0, "type": "drag", "x": 283.0, "y": 450.0, "dx": 120, "dy": 0, "dur": 0.6, "wait_s": 1.2}])
rc, t = tree("e8c", rec8, sp, 4.6)
tw = rect_of(t, "toolwindow-project")
check("E8c mid-drag 240->360 regression", rc == 0 and bool(tw) and abs(tw[2] - 360.0) <= 3.0, (rc, tw))
sp = script("e8d", [{"t": 0.6, "focus_key": "workbench-frame"}])
rc, t = tree("e8d", rec, sp, 2.4, ["--evidence-action", "vcs.branches"])
check("E8d popup coexists with named stripes", rc == 0 and rect_of(t, "branch-search") is not None, (rc, rect_of(t, "branch-search")))

with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe_mtime": time.ctime(os.path.getmtime(EXE)), "checks": RESULTS, "pids": PIDS}, f, indent=1)
fails = [r for r in RESULTS if not r["ok"]]
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(fails)), flush=True)
