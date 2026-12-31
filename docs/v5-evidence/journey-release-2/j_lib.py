# GitRune V5 release-build full-journey evidence driver (journey-rel2) - library part.
# Canonical release exe 0.5.0-alpha1 (mtime 2026-12-31 07:16:26, 71,759,872 B,
# sha256 C74CB50F...45111) copied byte-identically to %TEMP%\v5jr2\rel.exe so an
# image-lock surprise can never stall the run. Discipline (v5-lessons 4-15): async/UX
# regressions run on RELEASE. Popen + taskkill OWN pids ONLY (user window 20748 NEVER;
# never /IM). NO src changes, NO git writes to the main repo, NO commits.
# Stages share ONE recents dir (journey-rel pattern).
import hashlib, json, os, re, subprocess, sys, time

try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

MODE = sys.argv[1] if len(sys.argv) > 1 else "jr"
BASE = os.path.join(os.environ["TEMP"], "v5jr2")
EXE = os.path.join(BASE, "rel.exe")            # byte-identical copy of the canonical exe
CANON = r"E:\rust-target\release\gitrune-desktop.exe"
REPO = os.path.join(BASE, "repo")
REC = os.path.join(BASE, "rec")
GIT = ["git", "-C", REPO, "-c", "core.autocrlf=false", "-c", "user.name=heoo0124",
       "-c", "user.email=heoo0124@example.com"]
USER_PIDS = [20748]
PIDS = []
SEEDT0 = time.time()

# spec tokens (identity oracle since hf17a S-1: dumps carry the RAW spec hex)
SEL = "#d0dffe"        # --bg-tree-selected light           (tokens.css:684)
SEL_IN = "#e9eaee"     # --bg-tree-selected-inactive light  (:685)  hf19 #7
GUT = "#aeb3c2"        # --fg-gutter light                  (:478)  hf21 F-A
SCRIM_L = "#00000029"  # --bg-scrim rgba(0,0,0,.16)         (:666)  hf17b
SCRIM_D = "#00000073"  # --bg-scrim rgba(0,0,0,.45)         (:313)  hf17b
KW_L, FN_L, PRM_L, NUM_L, COM_L = "#0033b3", "#00627a", "#080808", "#1750eb", "#8c8c8c"
KW_D, FN_D, PRM_D, NUM_D, COM_D = "#cf8e6d", "#56a8f5", "#bcbec4", "#2aacb8", "#7a7e85"
MATCH_L, CUR_L = "#fee6b1", "#fcd47e"           # hf22 search-match pair, light
STAND_L = "#c9e3ff"                             # hf22 pane-blur stand-in, light
SUBJ1 = "journey rel2: release balloon adopt lane (short subject)"
SUBJ_LONG = ("journey rel2: the release subject typed at every=0.006 pacing must land IN the "
             "field with every character kept, unlike the default-pacing practice pass")
README_V0 = ("# journey-demo\n\nA demo repository for the release journey.\n"
             "\n## Usage\n\ncargo run\n\n## Release journey rel2\n\n"
             "editing from the canonical 07:16:26 release build.\n").encode("utf-8")
NEWTXT_V0 = b"untracked scratch file rel2\n"

# app.py head replicates es-demo geometry (hf22/hf23 pixel zones): text x0=327, row0 y=88,
# ROW_H 22, ~7.2 pt/char at 1440x900 scale 2.
APPLY_SRC = "".join("def func_%d(value):\n    total = value * %d + 12\n"
                    "    return total  # comment %d\n" % (i, i, i) for i in range(1, 13))
CART_RS = "pub fn total(items: &[i32]) -> i32 { items.iter().sum::<i32>() * 100 / 100 }\n"

ST = {"checks": [], "runs": {}, "gitcli": {}, "bytes": {}, "notes": []}

SEED_EPOCH = {}  # subject -> epoch ms (git stamps == this exact instant, naive-local ISO)


def g(*args, check=True, date=None):
    e = dict(os.environ)
    if date:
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

    def commit(msg, minutes_ago):
        SEED_EPOCH[msg] = int((time.time() - minutes_ago * 60) * 1000)
        g("commit", "-q", "-m", msg, date=iso(minutes_ago))

    w("README.md", "# journey-demo\n\nA demo repository for the release journey.\n")
    w("app.py", APPLY_SRC)
    w("cart.rs", "pub fn total(items: &[i32]) -> i32 { items.iter().sum() }\n")
    g("add", "-A")
    commit("init project", 5 * 24 * 60)
    w("README.md", "# journey-demo\n\nA demo repository for the release journey.\n\n## Usage\n\ncargo run\n")
    g("add", "-A")
    commit("docs: usage section", 3 * 24 * 60)
    w("cart.rs", CART_RS)
    g("add", "-A")
    commit("feat: cart totals", 26 * 60)
    w("app.py", APPLY_SRC + "def func_13(value):\n    total = value * 13 + 42\n")
    g("add", "-A")
    commit("refactor: price helper", 5 * 60 + 20)
    w("cart.rs", CART_RS.replace("* 100 / 100", "* 100 / 100  # guard"))
    g("add", "-A")
    commit("feat: pricing guard", 95)
    g("checkout", "-q", "-b", "feature")
    w("flag.rs", "pub const FLAG: bool = true;\n")
    g("add", "-A")
    commit("wip: feature flag", 38)
    g("checkout", "-q", "main")
    SEED_EPOCH["Merge branch 'feature'"] = int((time.time() - 15 * 60) * 1000)
    d = iso(15)
    e = dict(os.environ)
    e["GIT_AUTHOR_DATE"] = d
    e["GIT_COMMITTER_DATE"] = d
    r = subprocess.run(GIT + ["merge", "-q", "--no-ff", "-m", "Merge branch 'feature'", "feature"],
                       capture_output=True, text=True, env=e)
    assert r.returncode == 0, r.stderr
    g("tag", "v1.0")
    w("CHANGELOG.md", "# Changelog\n\n- v1.0 first cut\n")
    g("add", "-A")
    commit("chore: add CHANGELOG", 4)
    # The app writes .gitrune/ into the project; pre-create + exclude it so project-tree row
    # ORDER is identical across stages (journey-rel lesson) and it never pollutes porcelain.
    os.makedirs(os.path.join(REPO, ".gitrune"), exist_ok=True)
    open(os.path.join(REPO, ".gitrune", "shelf.json"), "w", encoding="utf-8").write("{}\n")
    ex = os.path.join(REPO, ".git", "info", "exclude")
    open(ex, "a", encoding="utf-8").write(".gitrune/\n")
    w("README.md", README_V0.decode("utf-8"))
    w("loose/new.txt", NEWTXT_V0.decode("utf-8"))


def seed_rec():
    if os.path.exists(REC):
        subprocess.run(["cmd", "/c", "rd", "/s", "/q", REC], capture_output=True)
        time.sleep(0.4)
    os.makedirs(REC)
    open(os.path.join(REC, "settings.toml"), "w", newline="\n", encoding="utf-8").write(
        "[general]\nreopenLastProject = false\n")
    json.dump([{"path": REPO.replace("\\", "/"), "name": os.path.basename(REPO),
                "openedAtMs": time.time() * 1000, "branch": "main"}],
              open(os.path.join(REC, "recent.json"), "w", encoding="utf-8"))


def reset_layout():
    # Tool-window visibility persists per project in rec/layout.*.json; a stale
    # left:project=visible file can turn the stripe-project WAKE into a toggle-hide.
    # Delete before every stage so each process boots from the same fresh default.
    if os.path.isdir(REC):
        for f in os.listdir(REC):
            if f.startswith("layout."):
                os.remove(os.path.join(REC, f))


def run(tag, steps, at, tree_ats=(), snap=False, openrepo=True, extra=None, tz=None):
    reset_layout()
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
    if tree_ats:  # rune --tree-at is ONE comma-separated flag (repeats OVERWRITE)
        argv += ["--tree-at", ",".join(str(x) for x in tree_ats)]
    if snap:
        argv += ["--snap", os.path.join(BASE, "%s.%s.png" % (MODE, tag))]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = REC
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    if tz is not None:
        env["GITRUNE_TZ_OFFSET"] = str(tz)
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
    ST["runs"][tag] = {"rc": str(rc), "wall": round(time.time() - t0, 1), "at": at}
    flush()
    print("== %s rc=%s wall=%ss" % (tag, rc, round(time.time() - t0, 1)), flush=True)
    return rc, tp


def view(tp):
    if not os.path.exists(tp):
        return {"n": 0, "ks": [], "txt": {}, "lab": {}, "rect": {}, "fill": {}, "col": {},
                "rad": {}, "ts": {}, "texts": [], "foc": [], "title": None, "dark": None,
                "els": []}
    d = json.load(open(tp, encoding="utf-8-sig"))
    els = d.get("elements", [])
    txt, lab, rect, fill, col, rad, ts = {}, {}, {}, {}, {}, {}, {}
    for e in els:  # FIRST occurrence wins (journey-rel discipline: earliest dump key order)
        k = str(e.get("key") or "")
        if not k:
            continue
        if e.get("text") and k not in txt:
            txt[k] = str(e.get("text"))
        if e.get("label") and k not in lab:
            lab[k] = str(e.get("label"))
        if e.get("rect") and k not in rect:
            rect[k] = e.get("rect")
        if k not in fill and e.get("fill"):
            fill[k] = e.get("fill")
        if k not in col and e.get("color"):
            col[k] = str(e.get("color"))
        if k not in rad and e.get("radius") is not None:
            rad[k] = e.get("radius")
        if k not in ts and e.get("textStyle"):
            ts[k] = e.get("textStyle")
    return {"n": len(els), "ks": [str(e.get("key")) for e in els if e.get("key")], "txt": txt,
            "lab": lab, "rect": rect, "fill": fill, "col": col, "rad": rad, "ts": ts,
            "dark": d.get("dark_system"),
            "texts": [str(e.get("text")) for e in els if e.get("text")],
            "foc": [str(e.get("key")) for e in els if e.get("focused")],
            "title": d.get("title"), "els": els}


def mid(tp, i):
    return view(tp.replace(".tree.json", ".tree.%d.json" % i))


def K(v, pre):
    return [k for k in v["ks"] if k.startswith(pre)]


def hx(f):
    if f and len(f) == 9 and f.endswith("ff"):
        return f[:7]
    return f


def fill_of(v, key):
    return hx(v["fill"].get(key))


def ink_of(v, key):
    c = v["col"].get(key)
    return hx(c) if c else None


def add(name, ok, detail=""):
    ST["checks"].append({"check": name, "pass": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + "  | " + str(detail)[:220], flush=True)
    flush()


def flush():
    json.dump(ST, open(os.path.join(BASE, "%s-results.json" % MODE), "w", encoding="utf-8"),
              indent=1)


def asciiish(x):
    return str(x).encode("ascii", "replace").decode()


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


def over(base, top, alpha):
    b, t = base.lstrip("#"), top.lstrip("#")
    return "#%02x%02x%02x" % tuple(round(int(b[i:i + 2], 16) * (1 - alpha) + int(t[i:i + 2], 16) * alpha)
                                   for i in (0, 2, 4))


TAP = lambda t, key, w=2.0: {"t": t, "type": "tap", "key": key, "wait_s": w}
DBL = lambda t, key, w=2.5: {"t": t, "type": "double-click", "key": key, "wait_s": w}
TYP = lambda t, text, w=2.0, every=0.006: {"t": t, "type": "type", "text": text, "wait_s": w,
                                           "every": every}
MV = lambda t, key, w=1.4: {"t": t, "type": "move", "key": key, "wait_s": w}
SEC = lambda t, key, w=1.4: {"t": t, "type": "secondary-click", "key": key, "wait_s": w}
KEY = lambda t, name, w=2.0, **kw: dict({"t": t, "type": "key", "name": name, "wait_s": w}, **kw)
TX = lambda t, x, y, w=1.5: {"t": t, "type": "tap", "x": x, "y": y, "wait_s": w}
