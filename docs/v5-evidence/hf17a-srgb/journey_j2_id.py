# GitRune V5 release-build user-journey evidence driver (journey-rel).
# Discipline: RELEASE exe only (E:\rust-target\release, hf2-hf9 build 19:02:44);
# Popen + taskkill OWN pids only; user window 21796 NEVER touched; stages share ONE
# recents dir; NO src changes; NO git writes to the real repo; demo repo is script-seeded.
# Hotfix-14 quick: trimmed to J1+J2 (log rows load regression). Usage: python journey_j2.py
import hashlib, json, os, re, shutil, subprocess, sys, time

try:  # GBK console would choke on the UI's U+2194 / U+2022 glyphs
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

MODE = "h14j2"
BASE = os.environ.get("JR_BASE") or os.path.join(os.environ["TEMP"], "v5h17a", "jr")
EXE = os.environ.get("JR_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
REPO = os.path.join(BASE, "repo-practice" if MODE == "practice" else "repo")
REC = os.path.join(BASE, "rec-practice" if MODE == "practice" else "rec-journey")
GIT = ["git", "-C", REPO, "-c", "core.autocrlf=false", "-c", "user.name=heoo0124",
       "-c", "user.email=heoo0124@example.com"]
RESULTS = []
PIDS = []
USER_PIDS = [21796]
SUBJ1 = "journey: release re-run"
SUBJ2 = "journey: add loose file"
README_V0 = ("# journey-demo\n\nA demo repository for the release journey.\n"
             "\n## Usage\n\ncargo run\n\n## Release journey\n\nediting from the release build.\n").encode("utf-8")
NEWTXT_V0 = b"untracked scratch file\n"


def g(*args, check=True, date=None):
    e = dict(os.environ)
    if date:  # author AND committer stamps: the log column renders the COMMIT date
        e["GIT_AUTHOR_DATE"] = date
        e["GIT_COMMITTER_DATE"] = date
    r = subprocess.run(GIT + list(args), capture_output=True, text=True, env=e)
    if check:
        assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def iso(minutes_ago):
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(time.time() - minutes_ago * 60))


def w(rel, txt):
    p = os.path.join(REPO, rel.replace("/", os.sep))
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", newline="\n", encoding="utf-8") as f:
        f.write(txt)


def sha(b):
    return hashlib.sha256(b).hexdigest()[:16] if b else "-"


def seed_repo():
    if os.path.exists(REPO):
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", REPO], capture_output=True)
        time.sleep(0.5)
    os.makedirs(REPO)
    g("init", "-q", "-b", "main")
    g("config", "core.autocrlf", "false")
    g("config", "user.name", "heoo0124")
    g("config", "user.email", "heoo0124@example.com")
    w("README.md", "# journey-demo\n\nA demo repository for the release journey.\n")
    w("src/pricing.rs", "pub fn price(x: i32) -> i32 { x }\n")
    g("add", "-A")
    g("commit", "-q", "-m", "init project", date=iso(4 * 24 * 60))
    w("src/cart.rs", "pub fn total(items: &[i32]) -> i32 { items.iter().sum() }\n")
    g("add", "-A")
    g("commit", "-q", "-m", "feat: pricing module", date=iso(26 * 60))
    w("src/cart.rs", "pub fn total(items: &[i32]) -> i32 { items.iter().sum::<i32>() * 100 / 100 }\n")
    g("add", "-A")
    g("commit", "-q", "-m", "feat: cart totals", date=iso(9 * 60 + 30))
    w("README.md", "# journey-demo\n\nA demo repository for the release journey.\n\n## Usage\n\ncargo run\n")
    g("add", "-A")
    g("commit", "-q", "-m", "docs: usage section", date=iso(80))
    g("checkout", "-q", "-b", "feature")
    w("src/flag.rs", "pub const FLAG: bool = true;\n")
    g("add", "-A")
    g("commit", "-q", "-m", "wip: feature flag", date=iso(22))
    g("checkout", "-q", "main")
    w("src/pricing.rs", "pub fn price(x: i32) -> i32 { x.max(0) }\n")
    g("add", "-A")
    g("commit", "-q", "-m", "fix: rounding drift", date=iso(14))
    g("merge", "-q", "--no-ff", "-m", "Merge branch 'feature'", "feature", date=iso(10))
    g("tag", "v1.0")
    w("CHANGELOG.md", "# Changelog\n\n- v1.0 first cut\n")
    g("add", "-A")
    g("commit", "-q", "-m", "chore: add CHANGELOG", date=iso(4))
    g("checkout", "-q", "main")
    # the app writes .gitrune/ into the project; pre-create it so the project-tree row ORDER
    # is identical in every stage process (practice3: the dir appeared between dumps and
    # shifted tree-row indices -> double-click hit the wrong file). Keep it out of porcelain.
    os.makedirs(os.path.join(REPO, ".gitrune"), exist_ok=True)
    open(os.path.join(REPO, ".gitrune", "shelf.json"), "w", encoding="utf-8").write("{}\n")
    ex = os.path.join(REPO, ".git", "info", "exclude")
    open(ex, "a", encoding="utf-8").write(".gitrune/\n")
    # journey dirty state: modified README + untracked loose/new.txt
    w("README.md", README_V0.decode("utf-8"))
    w("loose/new.txt", NEWTXT_V0.decode("utf-8"))


def seed_rec():
    if os.path.exists(REC):
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", REC], capture_output=True)
        time.sleep(0.4)
    os.makedirs(REC)
    open(os.path.join(REC, "settings.toml"), "w", encoding="utf-8").write(
        "[general]\nreopenLastProject = false\n")
    json.dump([{"path": REPO.replace("\\", "/"), "name": os.path.basename(REPO),
                "openedAtMs": time.time() * 1000, "branch": "main"}],
              open(os.path.join(REC, "recent.json"), "w", encoding="utf-8"))


def run(tag, steps, at, tree_ats=(), snap=False, openrepo=True, extra=None, rec=None):
    sp = os.path.join(BASE, "%s.%s.script.json" % (MODE, tag))
    if steps is not None:
        json.dump(steps, open(sp, "w", encoding="utf-8"))
    tp = os.path.join(BASE, "%s.%s.tree.json" % (MODE, tag))
    for old in os.listdir(BASE):
        if old.startswith("%s.%s.tree." % (MODE, tag)) and old.endswith(".json"):
            os.remove(os.path.join(BASE, old))
    argv = [EXE, "--size", "1440x900", "--tree", tp, "--at", str(at), "--fps", "240"]
    if openrepo:
        argv += ["--open", REPO]
    if steps is not None:
        argv += ["--script", sp]
    if tree_ats:  # NOTE: rune --tree-at is ONE comma-separated flag (args.rs a.tree_at = parse
        argv += ["--tree-at", ",".join(str(x) for x in tree_ats)]  # _tree_at); repeats OVERWRITE
    if snap:
        argv += ["--snap", os.path.join(BASE, "%s.%s.png" % (MODE, tag))]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec or REC
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    errf = open(os.path.join(BASE, "%s.%s.err.txt" % (MODE, tag)), "w", encoding="utf-8")
    t0 = time.time()
    p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=errf, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=at * 6 + 300)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/F", "/PID", str(p.pid), "/T"], capture_output=True)
        rc = "TIMEOUT"
    errf.close()
    print("== %s rc=%s wall=%ss" % (tag, rc, round(time.time() - t0, 1)), flush=True)
    return rc, tp


def view(tp):
    if not os.path.exists(tp):
        return {"n": 0, "ks": [], "txt": {}, "lab": {}, "rect": {}, "texts": [], "foc": [], "title": None}
    d = json.load(open(tp, encoding="utf-8-sig"))
    els = d.get("elements", [])
    txt, lab, rect = {}, {}, {}
    for e in els:  # FIRST occurrence wins: the Commit-mode tree (with 'checked' aria states)
        k = str(e.get("key") or "")  # renders BEFORE the Git window's local tree with same keys
        if not k:
            continue
        if e.get("text") and k not in txt:
            txt[k] = str(e.get("text"))
        if e.get("label") and k not in lab:
            lab[k] = str(e.get("label"))
        if e.get("rect") and k not in rect:
            rect[k] = e.get("rect")
    return {"n": len(els), "ks": [str(e.get("key")) for e in els if e.get("key")], "txt": txt, "lab": lab,
            "rect": rect, "texts": [str(e.get("text")) for e in els if e.get("text")],
            "foc": [str(e.get("key")) for e in els if e.get("focused")], "title": d.get("title")}


def K(v, pre):
    return [k for k in v["ks"] if k.startswith(pre)]


def add(name, ok, detail=""):
    RESULTS.append({"check": name, "pass": bool(ok), "detail": str(detail)[:300]})
    print(("PASS " if ok else "FAIL ") + name + "  | " + str(detail)[:200], flush=True)


def mid(tp, i):
    return view(tp.replace(".tree.json", ".tree.%d.json" % i))


def asciiish(x):
    return str(x).encode("ascii", "replace").decode()


TAP = lambda t, key, w=2.0: {"t": t, "type": "tap", "key": key, "wait_s": w}
DBL = lambda t, key, w=2.5: {"t": t, "type": "double-click", "key": key, "wait_s": w}
TYP = lambda t, text, w=2.0: {"t": t, "type": "type", "text": text, "wait_s": w}
KEY = lambda t, name, w=2.0, **kw: dict({"t": t, "type": "key", "name": name, "wait_s": w}, **kw)


def git_visible():
    # cheap no-script probe: is the Git tool window the persisted visible bottom window?
    rc, tp = run("probe", [], 7, tree_ats=(5.0,))
    return "git-tabs" in mid(tp, 0)["ks"]


# =============================== stages ======================================
seed_repo()
seed_rec()
pre_readme = open(os.path.join(REPO, "README.md"), "rb").read()
pre_new = open(os.path.join(REPO, "loose", "new.txt"), "rb").read()
print("seed: README=%s new.txt=%s ncommits=%s" % (sha(pre_readme), sha(pre_new),
      g("rev-list", "--count", "--all").strip()), flush=True)

# ---- J1 boot: welcome -> tap recent-0 -> workbench --------------------------
rc, tp = run("j1", [TAP(1.8, "recent-0", 3.0)], 18, tree_ats=(1.0,), openrepo=False)
j1w, j1 = mid(tp, 0), view(tp)
add("J1 rc=0", rc == 0, rc)
add("J1 welcome frame at t=1.0: recent-0 row w/ project name + branch chip (txt lane)",
    "recent-0" in j1w["ks"] and j1w["txt"].get("recent-name-0") == os.path.basename(REPO)
    and j1w["txt"].get("recent-branch-name-0") == "main",
    (j1w["txt"].get("recent-name-0"), j1w["txt"].get("recent-branch-name-0")))
tlabels = sorted(v for k, v in j1["lab"].items() if k.startswith("tree-label-"))
rd_idx = next((i for i in range(24) if j1["lab"].get("tree-label-%d" % i) == "README.md"), None)
add("J1 workbench after tap recent-0: project tree rows (README.md among labels)",
    len(K(j1, "tree-row-")) >= 5 and "README.md" in tlabels, tlabels)
sc = j1["txt"].get("status-clock", "")
add("J1 status-bar clock HH:MM", bool(re.match(r"^\d{1,2}:\d{2}$", sc)), sc)
add("J1 branch-widget (toolbar) shows main", j1["lab"].get("branch-widget") == "main", j1["lab"].get("branch-widget"))
add("J1 stripe buttons mounted", all(k in j1["ks"] for k in
    ("stripe-button-project", "stripe-button-commit", "stripe-button-git")), K(j1, "stripe-button-"))

# ---- J2 log: stripe git -> Log tab -> rows WITHOUT any further input (hf9) ----
steps = ([] if git_visible() else [TAP(2.6, "stripe-button-git", 2.4)]) + [TAP(6.4, "git-tab-log", 3.5)]
rc, tp = run("j2", steps, 44, tree_ats=(12.0,), snap=(MODE == "final"))
j2 = view(tp)
rows = sorted(set(k for k in j2["ks"] if re.match(r"^log-row-\d+$", k)))
graphs = sorted(set(k for k in j2["ks"] if re.match(r"^log-graph-\d+$", k)))
subs = [j2["txt"].get("log-subject-%d" % i, "") for i in range(8)]
dates = [j2["txt"].get("log-col-date-%d" % i, "") for i in range(8)]
reflabs = sorted(set(v for k, v in j2["lab"].items() if re.match(r"^log-ref-\d+-\d+$", k) and v))
add("J2 rc=0", rc == 0, rc)
add("J2 log rows >=8 adopted with NO input after ~t=10 (hf9 wake lane, release)",
    len(rows) >= 8, "rows=%d last_event=%.1fs dump@12 final@44" % (len(rows), steps[-1]["t"] + steps[-1]["wait_s"]))
add("J2 graph lanes mounted (merge visible)", len(graphs) >= 5, len(graphs))
add("J2 top-3 subjects verbatim (seed order)",
    subs[:3] == ["chore: add CHANGELOG", "Merge branch 'feature'", "fix: rounding drift"], asciiish(subs[:3]))
buck = [d for d in dates if ("min ago" in d or d.startswith("Today") or d.startswith("Yesterday")
        or re.match(r"^\d{2}\.\d{2}\.\d{4}", d))]
add("J2 date buckets: relative + Today/Yesterday/absolute all render (4-day seed)",
    len(buck) >= 6 and any("min ago" in d for d in dates) and any(d.startswith("Today") for d in dates)
    and any(d.startswith("Yesterday") for d in dates) and any(re.match(r"^\d{2}\.\d{2}\.\d{4}", d) for d in dates),
    dates[:8])
add("J2 ref labels branch main + branch feature + tag v1.0 render",
    "branch main" in reflabs and "branch feature" in reflabs and "tag v1.0" in reflabs, reflabs)
add("J2 no loading placeholder at final", not K(j2, "log-loading"), asciiish(K(j2, "log-")[:3]))

# ---- h14 quick stop: J1+J2 only (log rows still load after #4 pl / #9 band) ----
with open(os.path.join(BASE, "j2-results.json"), "w", encoding="utf-8") as f:
    json.dump({"rows": RESULTS, "pass": sum(1 for r in RESULTS if r["pass"]),
               "total": len(RESULTS), "exe": EXE}, f, indent=1)
print("J2QUICK SUMMARY %d/%d" % (sum(1 for r in RESULTS if r["pass"]), len(RESULTS)), flush=True)
for p in PIDS:
    subprocess.run(["taskkill", "/PID", str(p), "/T", "/F"], capture_output=True)
print("ALL DONE", flush=True)
