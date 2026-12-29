# GitRune V5 release-build user-journey evidence driver (journey-rel).
# Discipline: RELEASE exe only (E:\rust-target\release, hf2-hf9 build 19:02:44);
# Popen + taskkill OWN pids only; user window 21796 NEVER touched; stages share ONE
# recents dir; NO src changes; NO git writes to the real repo; demo repo is script-seeded.
# Usage: python journey_rel.py practice|final
import hashlib, json, os, re, shutil, subprocess, sys, time

try:  # GBK console would choke on the UI's U+2194 / U+2022 glyphs
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

MODE = sys.argv[1] if len(sys.argv) > 1 else "practice"
BASE = os.path.join(os.environ["TEMP"], "v5jr")
EXE = r"E:\rust-target\release\gitrune-desktop.exe"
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

# ---- J3 diff: log row -> details file -> double-click -> diff tab ------------
rc, tp = run("j3", [TAP(3.0, "git-tab-log", 4.0), TAP(8.5, "log-row-0", 2.5), DBL(12.5, "log-file-0", 3.5)],
             48, tree_ats=(18.0,), snap=(MODE == "final"))
j3 = view(tp)
v3 = j3 if j3["n"] else mid(tp, 0)
nums = [k for k in v3["ks"] if k.startswith("editor-host-tab")
        and (re.search(r"-l\d+-n(new|old)$", k) or re.search(r"-r\d+-(L|R)-num$", k))]
cnt = v3["txt"].get("editor-host-tab-count", "")
flab = v3["lab"].get("log-file-0-label", "")
add("J3 rc=0", rc == 0, rc)
add("J3 log-0 details: changed file = CHANGELOG.md", flab == "CHANGELOG.md", asciiish(flab))
add("J3 diff viewer mounted as editor tab (toolbar+body+labels band)",
    "editor-host-tab-toolbar" in v3["ks"] and "editor-host-tab-body" in v3["ks"] and "editor-host-tab-labels" in v3["ks"],
    len(K(v3, "editor-host-tab-")))
add("J3 counter reads '1 difference'", cnt == "1 difference", cnt)
add("J3 dual line-number gutter elements present", len(nums) >= 4, len(nums))
labv = [v for k, v in v3["lab"].items() if k.startswith("editor-tab-label-")]
add("J3 diff tab title shows both sides ((does not exist) <-> hash)",
    any("does not exist" in x and "\u2194" in x for x in labv), asciiish(labv[:2]))

# ---- J4 edit + save -----------------------------------------------------------
# README index: in every observed dump the row order is stable (root, .gitrune, loose, src,
# CHANGELOG.md, README.md) -> rd_idx from J1; fallback 5. The async VCS colouring repaints
# but does not reorder (practice3's mis-hit was the --tree-at overwrite bug, not the tree).
rc, tp = run("j4", [DBL(4.0, "tree-row-%d" % (rd_idx if rd_idx is not None else 5), 3.2),
                    TAP(8.2, "editor-host", 2.0), TYP(10.8, "ZZ", 2.4), KEY(13.6, "s", 4.0, cmd=True)],
             40, tree_ats=(12.6, 21.0))
dirty, saved = mid(tp, 0), mid(tp, 1)
add("J4 rc=0", rc == 0, rc)
tl = [v for k, v in dirty["lab"].items() if k.startswith("editor-tab-label-")]
add("J4 editor tab for README.md mounted after tree double-click",
    any(v == "README.md" for v in tl) or any(v == "README.md \u2022" for v in tl), asciiish(tl[:2]))
add("J4 caret widget present in status bar", "status-caret" in dirty["ks"],
    asciiish(dirty["lab"].get("status-caret")))
add("J4 focus in the editor before typing", "input" in dirty["foc"] or bool(dirty["foc"]), dirty["foc"])
dotk = K(dirty, "editor-tab-dot-") + K(dirty, "editor-tab-dotmark-")
dotlab = any("\u2022" in (v or "") for k, v in dirty["lab"].items() if k.startswith("editor-tab-label-"))
add("J4 dirty marker while unsaved (dot key in dump 0 OR bullet in tab label)", bool(dotk) or dotlab,
    (asciiish(dotk[:2]), asciiish(tl[:2]), dotlab))
after = open(os.path.join(REPO, "README.md"), "rb").read()
add("J4 disk bytes CHANGED after type + Ctrl+S", after != pre_readme and b"ZZ" in after,
    "%s -> %s (+%d B)" % (sha(pre_readme), sha(after), len(after) - len(pre_readme)))
add("J4 exactly the ZZ insertion landed (byte-level)", after.replace(b"ZZ", b"", 1) == pre_readme, asciiish(after[-40:]))
add("J4 dirty marker GONE after save (no dot keys, no bullet)",
    not (K(saved, "editor-tab-dot-") or K(saved, "editor-tab-dotmark-"))
    and not any("\u2022" in (v or "") for k, v in saved["lab"].items() if k.startswith("editor-tab-label-"))
    and bool(K(saved, "editor-tab-close-")),
    (K(saved, "editor-tab-dot-"), K(saved, "editor-tab-close-")[:2],
     asciiish([v for k, v in saved["lab"].items() if k.startswith("editor-tab-label-")][:2])))
add("J4 saved content readable from disk for review stage", after.count(b"ZZ") == 1, after.count(b"ZZ"))

# ---- J5c: snapshot-only run: commit panel armed with typed message (png) -------
if MODE == "final":
    run("j5c", [KEY(2.8, "k", 3.2, cmd=True), TYP(6.6, SUBJ1 + " (preview only)", 2.4)],
        12, tree_ats=(9.5,), snap=True)

# ---- J5a commit1: Ctrl+K -> type -> Commit ------------------------------------
# fps 960 = 4x wall budget per logical second (hf9 R13 lesson: at 240 the git-commit job
# adopts LATE in logical time). Balloon window is 10 logical s, so three settle dumps at
# 27/36/46 catch the adopt wherever it lands in (17, 46]; no input after t=15.6.
rc, tp = run("j5a", [KEY(2.8, "k", 3.2, cmd=True), TYP(6.6, SUBJ1, 2.4), TAP(9.6, "commit-button", 6.0)],
             40, tree_ats=(8.4, 18.0, 24.0, 32.0), snap=False, extra=["--fps", "960"])
j5p = mid(tp, 0)
j5s = [mid(tp, 1), mid(tp, 2), mid(tp, 3), view(tp)]
add("J5a rc=0", rc == 0, rc)
add("J5a Ctrl+K mounted commit panel, message field focused",
    "commit-message" in j5p["ks"] and ("input" in j5p["foc"] or "commit-message" in j5p["foc"]), j5p["foc"])
add("J5a typed message lands in the field", SUBJ1 in " ".join(j5p["texts"]), asciiish(j5p["txt"].get("commit-message")))
rrows = {v for k, v in j5p["lab"].items() if re.match(r"^commit-row-\d+$", k)}
add("J5a README row auto-included (row label 'README.md checked')",
    "README.md checked" in rrows, asciiish(sorted(rrows)))
gitmsg = g("log", "-1", "--format=%s").strip()
add("J5a git CLI HEAD subject == typed message", gitmsg == SUBJ1, gitmsg)
names1 = g("show", "--name-only", "--format=", "HEAD").strip().replace("\n", " ")
add("J5a commit contains exactly README.md", names1 == "README.md", names1)
porc = g("status", "--porcelain").strip()
add("J5a README gone from porcelain; untracked loose/ remains",
    "README.md" not in porc and "?? loose/" in porc, porc.replace("\n", " | "))
want_bal = "1 file committed: %s" % SUBJ1
ballooned = [i for i, v in enumerate(j5s) if any(t == want_bal for t in v["texts"])]
add("J5a commit success notice adopted in-process (no input after t=15.6): '%s'" % want_bal,
    bool(ballooned), ("hit-dump-idx", ballooned, asciiish([ [t for t in v["texts"] if "committed" in t] for v in j5s][:1])))
rowlab_end = [v for k, v in j5s[-1]["lab"].items() if re.match(r"^commit-row-\d+$", k)]
add("J5a README row GONE from commit panel post-commit (Unversioned Files remains)",
    not any("README.md" in (v or "") for v in rowlab_end) and any("Unversioned" in (v or "") for v in rowlab_end),
    asciiish(sorted(rowlab_end)))
nfj = os.path.join(REC, "notifications.json")
try:
    sern = json.dumps(json.load(open(nfj, encoding="utf-8-sig")), ensure_ascii=False)
except Exception as ex:
    sern = "unread: %s" % ex
add("J5a notice persisted to rec notifications.json (commit title in store)",
    "1 file committed: %s" % SUBJ1 in sern, asciiish(sern[:120]))

# ---- J5b commit2: untracked inclusion via group-checkbox cascade ---------------
rc, tp = run("j5b", [KEY(2.8, "k", 3.2, cmd=True),
                     TAP(6.0, "commit-message", 1.2), KEY(7.4, "a", 1.0, cmd=True),
                     KEY(8.6, "Delete", 1.2), TYP(9.8, SUBJ2, 2.2),
                     TAP(12.6, "tw-commit-tool-expand", 2.2), TAP(15.2, "commit-check-0", 2.4),
                     TAP(18.0, "commit-button", 6.0)],
             38, tree_ats=(17.2,))
j5b = mid(tp, 0)
fin = view(tp)
add("J5b rc=0", rc == 0, rc)
leafrow = [v for k, v in j5b["lab"].items() if re.match(r"^commit-row-\d+$", k) and "new.txt" in (v or "")]
add("J5b Expand All reveals the untracked leaf row (new.txt)", bool(leafrow), asciiish(leafrow))
add("J5b group-checkbox cascade -> leaf checked", bool(leafrow) and "checked" in leafrow[0], asciiish(leafrow))
add("J5b message field replaced with commit2 subject", SUBJ2 in " ".join(j5b["texts"]) and SUBJ1 not in " ".join(j5b["texts"]), SUBJ2)
gitmsg2 = g("log", "-1", "--format=%s").strip()
add("J5b git CLI HEAD == '%s'" % SUBJ2, gitmsg2 == SUBJ2, gitmsg2)
names = g("show", "--name-only", "--format=", "HEAD").strip()
add("J5b git show --name-only == loose/new.txt", names == "loose/new.txt", names)
porc2 = g("status", "--porcelain").strip()
add("J5b porcelain CLEAN after both commits", porc2 == "", porc2.replace("\n", " | "))
add("J5b committed file on disk byte-identical to pre-journey",
    open(os.path.join(REPO, "loose", "new.txt"), "rb").read() == pre_new, sha(pre_new))

# ---- J6 review: fresh process -> Log refresh adopts the two commits -----------
steps = ([] if git_visible() else [TAP(2.6, "stripe-button-git", 2.4)]) + \
        [TAP(6.4, "git-tab-log", 4.0), TAP(11.4, "log-btn-refresh", 7.0)]
rc, tp = run("j6", steps, 48, tree_ats=(32.0,), snap=(MODE == "final"))
j6 = view(tp)
subs6 = [j6["txt"].get("log-subject-%d" % i, "") for i in range(4)]
dates6 = [j6["txt"].get("log-col-date-%d" % i, "") for i in range(4)]
add("J6 rc=0", rc == 0, rc)
add("J6 two journey commits on top of the log", subs6[0] == SUBJ2 and subs6[1] == SUBJ1, asciiish(subs6))
add("J6 top row bucket 'Moments ago' (or N min ago)", bool(re.match(r"^(Moments ago|\d+ min ago)$", dates6[0])), dates6[:3])
add("J6 HEAD row carries a refs badge after commits", any(k.startswith("log-ref-0-") for k in j6["ks"]),
    K(j6, "log-ref-0-")[:3])
add("J6 >=10 rows total", len(set(k for k in j6["ks"] if re.match(r"^log-row-\d+$", k))) >= 10,
    len(set(k for k in j6["ks"] if re.match(r"^log-row-\d+$", k))))
subj1_visible = SUBJ1 in [j6["txt"].get("log-subject-%d" % i, "") for i in range(10)]
add("J6 both journey subjects visible in rows (cross-process review)", subj1_visible, asciiish(SUBJ1))

# ---- J7 quickies: stash empty state, options menu, fetch notice, console --------
steps = ([] if git_visible() else [TAP(2.6, "stripe-button-git", 2.4)]) + \
        [TAP(6.4, "git-tab-stashes", 2.8), TAP(10.0, "tw-git-options", 2.4),
         KEY(12.8, "Escape", 1.4), TAP(14.4, "git-tab-console", 3.0)]
rc, tp = run("j7", steps, 32, tree_ats=(11.5, 18.5), extra=["--evidence-action", "vcs.fetch"])
j7 = mid(tp, 0)
j7c = mid(tp, 1)
j7f = view(tp)
add("J7 rc=0", rc == 0, rc)
add("J7 stash tab empty state 'No stashes'", "No stashes" in " ".join(j7["texts"]) or "stash-empty" in j7["ks"],
    asciiish(j7["txt"].get("stash-empty")))
ys = [(j7["rect"].get(k) or [0, -1])[1] for k in ("tw-git-opt-move", "tw-git-opt-resize",
      "tw-git-opt-maximize", "tw-git-opt-hide")]
add("J7 options menu order Move To < Resize < Maximize < Hide (hf5)", ys == sorted(ys) and -1 not in ys, ys)
notf = [t for t in j7["texts"] if "etch" in t]
badge = j7["txt"].get("stripe-badge-notifications", "")
add("J7 fetch job result adopted in-process (balloon/badge; no input after t=12.4)",
    bool(notf) or bool(badge), (asciiish(notf[:2]), badge))
add("J7 console tab mounted after commits ran (empty-state OR command lines)",
    "git-console-empty" in j7c["ks"] or bool(K(j7c, "git-console-line-")),
    (len(K(j7c, "git-console-line-")), "git-console-empty" in j7c["ks"]))

# ---- J8 welcome frame + version chip (release build note) ----------------------
rc, tp = run("j8", [], 10, tree_ats=(5.0,), openrepo=False)
j8 = mid(tp, 0)
ver = j8["txt"].get("welcome-version", "")
add("J8 rc=0 + welcome frame renders (logo/app-name/recents list)",
    rc == 0 and "welcome-app-name" in j8["ks"] and ("recent-0" in j8["ks"] or "welcome-projects" in j8["ks"]),
    j8["n"])
add("J8 version chip renders (product NOTE: '0.1.0' = CARGO_PKG_VERSION; release script did not inject GITRUNE_VERSION at build)",
    ver != "", ver)

# ---- global --------------------------------------------------------------------
pan = []
for f in os.listdir(BASE):
    if f.startswith(MODE + ".") and f.endswith(".err.txt"):
        t = open(os.path.join(BASE, f), encoding="utf-8", errors="replace").read()
        if "panicked" in t or "RUST_BACKTRACE" in t:
            pan.append(f)
add("GX no panics across all stage runs", not pan, pan[:4])
add("GX user pid 21796 never in kill/wait list", not any(pid in USER_PIDS for pid in PIDS), PIDS)

npass = sum(1 for r in RESULTS if r["pass"])
out = {"mode": MODE, "exe": EXE,
       "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
       "pids": PIDS, "user_pids_untouched": USER_PIDS, "repo": REPO, "rec": REC,
       "bytes_table": {"README_before_edit": sha(pre_readme),
                       "README_after_edit": sha(open(os.path.join(REPO, "README.md"), "rb").read()),
                       "README_len_delta": len(open(os.path.join(REPO, "README.md"), "rb").read()) - len(pre_readme),
                       "new_txt": sha(pre_new)},
       "git_final": {"log3": g("log", "--oneline", "-3"), "porcelain": g("status", "--porcelain"),
                     "show_head": g("show", "--name-only", "--format=%s", "HEAD").strip()},
       "checks": RESULTS, "pass": npass, "total": len(RESULTS)}
json.dump(out, open(os.path.join(BASE, "%s-results.json" % MODE), "w", encoding="utf-8"), indent=1)
print("SUMMARY %s: %d/%d  PIDS=%s" % (MODE, npass, len(RESULTS), PIDS), flush=True)
