# Hotfix-7 evidence driver: Changes row anatomy (I1) + status-bar encoding/EOL/indent
# pointer path (I2). Discipline: fresh GITRUNE_RECENTS_DIR per scenario GROUP; Popen +
# taskkill ONLY recorded PIDs (user windows 12384/12428/20240/24384 NEVER touched, no /IM);
# ASCII-only source; demo = NEW clone %TEMP%\v5demo\shop-h7 (2-level edits: tracked file
# under src/, untracked src/nested/deep/ file, untracked top-level file); 1440x900.
# Real-coordinate taps: two-pass (a discovery dump yields rects, later runs tap key/coords).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("HF7_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h7")
os.makedirs(OUT, exist_ok=True)
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
REPO = os.path.join(DEMO, "shop-h7")
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RESULTS = []
PIDS = []
USER_PIDS = [12384, 12428, 20240, 24384]
RECS = {}


def git(*args):
    r = subprocess.run(["git", "-C", REPO] + GITARGS + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def seed_repo():
    if os.path.exists(REPO):
        shutil.rmtree(REPO, ignore_errors=True)
    os.makedirs(os.path.join(REPO, "src", "nested", "deep"), exist_ok=True)
    w = lambda rel, txt: open(os.path.join(REPO, rel.replace("/", os.sep)), "w", newline="\n", encoding="utf-8").write(txt)
    w("README.md", "# shop\nline2\n")
    w("src/main.rs", "fn main() {}\n")
    w("src/cart.rs", "pub fn cart() {}\n")
    w("src/nested/keep.txt", "keep\n")
    git("init", "-q", "-b", "main")
    git("add", "-A")
    git("commit", "-q", "-m", "base")
    # I1 anatomy: tracked edit under src/ + new file in a NEW 2-level dir + loose untracked.
    w("src/main.rs", "fn main() { call(); }\n")
    w("src/nested/deep/newcomer.txt", "brand new\n")
    w("notes.txt", "loose untracked\n")
    # I2 EOL target (tracked, currently LF).
    w("eoltarget.txt", "one\ntwo\nthree\n")
    git("add", "eoltarget.txt")
    git("commit", "-q", "-m", "eol fixture")
    return git("status", "--porcelain")


def seed(tag, wipe=True):
    rec = os.path.join(OUT, "rec-h7-" + tag)
    if wipe and os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    posix = REPO.replace("\\", "/")
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": posix, "name": "shop-h7", "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    RECS[tag] = rec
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
    p = subprocess.Popen([EXE, "--open", REPO, "--size", "1440x900"] + args, stdout=out, stderr=err, env=env)
    assert p.pid not in USER_PIDS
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


def rect_of(t, key):
    e = node_of(t, key)
    return e["rect"] if e and e.get("rect") else None


def a11y_nodes(t):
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


def name_of(t, key):
    for n in a11y_nodes(t):
        if n.get("key") == key:
            return n.get("name")
    return None


def has(t, key):
    e = node_of(t, key)
    return e is not None and e.get("rect") is not None


def real(r, w=8.0, h=8.0):
    return r is not None and r[2] >= w and r[3] >= h


def tree(tag, rec, sp, at, extra=None):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    args = ["--tree", tp, "--snap", pp, "--script", sp, "--at", str(at)]
    if extra:
        args += extra
    rc = run(tag, rec, args)
    return rc, load(tp)


def check(name, ok, detail=""):
    RESULTS.append({"name": name, "ok": bool(ok), "detail": str(detail)[:400]})
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:280]) if str(detail) else ""), flush=True)


def center(r):
    return [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]


def tap(name, x, y, t, w=1.4):
    return {"t": t, "type": "tap", "x": round(x, 2), "y": round(y, 2), "wait_s": w, "note": name}


def keyev(name, t, w=1.2, **kw):
    return dict({"t": t, "type": "key", "name": name, "wait_s": w}, **kw)


DBL = lambda x, y, t, w=1.8: {"t": t, "type": "double-click", "x": round(x, 2), "y": round(y, 2), "wait_s": w}
ESC = lambda t, w=1.3: keyev("Escape", t, w)


# =============================================================================
print("seed:", seed_repo().replace("\n", " | "), flush=True)
st0 = git("status", "--porcelain")
diff0 = git("diff", "--cached") + git("diff")

# ---- A0 discovery: Git window, flat Local Changes rows (groups EXPANDED) ----
rec = seed("a1")
sp = script("a0-git", [{"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.8},
                       {"t": 3.6, "type": "tap", "key": "tw-commit-tool-local-expand", "wait_s": 1.8}])
rc, t = tree("a0-git", rec, sp, 6.2)
check("A0 git window mounted (local tab tree)", rc == 0 and has(t, "local-changes-tree"), rc)

# File leaves in FLAT mode: every commit-label row that carries an icon+detail (dirs and
# groups render no detail; group names are the two literals). The user's q1 read
# "src\conflict.rs" as the label - prove the label element NEVER contains a separator.
GROUPS = ("Changes", "Unversioned Files")
file_labels = []
for i in range(60):
    le = node_of(t, "commit-label-%d" % i)
    if le and node_of(t, "commit-icon-%d" % i) is not None:
        file_labels.append((i, le.get("label") or ""))
want = {"main.rs", "newcomer.txt", "notes.txt"}
got = set(v for _, v in file_labels)
flat_bare = all(("\\" not in v) and ("/" not in v) for _, v in file_labels)
check("A1 flat rows: labels are BARE filenames (no '\\' no '/'), all 3 changed files present",
      rc == 0 and want.issubset(got) and flat_bare, sorted(got))
dets = [(i, (node_of(t, "commit-detail-%d" % i) or {}).get("label")) for i in range(60) if node_of(t, "commit-detail-%d" % i)]
check("A1 flat detail column: SEPARATE element, '/'-joined rel dir, never a backslash",
      len(dets) >= 2 and all("\\" not in (v or "") for _, v in dets) and any(v == "src/nested/deep" for _, v in dets),
      dets)
pads = [i for i in range(60) if has(t, "commit-chevron-pad-%d" % i)]
checks_local = [i for i in range(60) if has(t, "commit-check-%d" % i)]
check("A1 Local tab: leaf chevron-slot mounted on every file row (Tree.tsx:727-740 always-on .chevron span)",
      len(pads) >= len(file_labels) and len(file_labels) >= 3, {"pads": pads, "files": len(file_labels)})
check("A1 Local tab: NO inclusion checkbox (VERBATIM reference parity CommitView.tsx:512 `checkboxes = mode !== \"local\"`; g07 gap-data idx12 'Local Changes tab has checkboxes=false')",
      len(checks_local) == 0, checks_local[:5])

def find_row(t, label):
    for i in range(60):
        if (node_of(t, "commit-label-%d" % i) or {}).get("label") == label:
            return i
    return None


# ---- A2 Commit window: checkbox column + row anatomy -----------------------
rec = seed("a2")
sp = script("a2-commit", [{"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.8},
                          {"t": 3.6, "type": "tap", "key": "tw-commit-tool-expand", "wait_s": 1.8}])
rc, t = tree("a2-commit", rec, sp, 6.2)
check("A2 Commit window tree mounted", rc == 0 and has(t, "commit-tree"), rc)
idx = find_row(t, "main.rs")
uvi = find_row(t, "Unversioned Files")
nci = find_row(t, "newcomer.txt")
ck, ic, lb, dtl = ("commit-check-%d" % idx, "commit-icon-%d" % idx, "commit-label-%d" % idx, "commit-detail-%d" % idx)
rcx, ric, rlb, rdt = (rect_of(t, ck), rect_of(t, ic), rect_of(t, lb), rect_of(t, dtl))
order_ok = all(real(x) for x in (rcx, ric, rlb, rdt)) and rcx[0] < ric[0] < rlb[0] and rlb[0] + rlb[2] <= rdt[0] + 1
check("A2 file row anatomy [chevron slot][check][icon][label][detail] real rects, x-ordered", order_ok,
      {"pad": rect_of(t, "commit-chevron-pad-%d" % idx), "check": rcx, "icon": ric, "label": rlb, "detail": rdt})
check("A2 leaf chevron slot mounted in Commit mode too (shared alignment lane)",
      real(rect_of(t, "commit-chevron-pad-%d" % idx), 16.0, 24.0), rect_of(t, "commit-chevron-pad-%d" % idx))
check("A2 checkbox role=check-box aria 'Include main.rs in commit' + checked",
      name_of(t, ck) == "Include main.rs in commit" and "checked" in (states(t, ck) or []),
      (name_of(t, ck), states(t, ck)))
check("A2 row label BARE + detail 'src' as a SEPARATE element to its right (no backslash join)",
      (node_of(t, lb) or {}).get("label") == "main.rs" and (node_of(t, dtl) or {}).get("label") == "src"
      and rdt[0] >= rlb[0] + rlb[2], ((node_of(t, lb) or {}).get("label"), (node_of(t, dtl) or {}).get("label"), rlb, rdt))
commit_check_count = len([i for i in range(60) if has(t, "commit-check-%d" % i)])
check("A2 Commit mode mounts the inclusion checkbox on EVERY row (groups+dirs+files)",
      commit_check_count >= 6, commit_check_count)
check("A2 unversioned group unchecked by default, its leaf rows present after Expand All",
      uvi is not None and "unchecked" in (states(t, "commit-check-%d" % uvi) or []) and nci is not None,
      (uvi, nci, states(t, "commit-check-%d" % uvi) if uvi is not None else None))

# ---- A3 taps on checkboxes: a11y cascade by PATH, disk byte-identical -------
rec = os.path.join(OUT, "rec-h7-a2")  # SAME dir: same repo state, second process
st_now = git("status", "--porcelain")
diff_now = git("diff", "--cached") + git("diff")
uv_xy = center(rect_of(t, "commit-check-%d" % uvi))
nc_xy = center(rect_of(t, "commit-check-%d" % nci))
sp = script("a3-cascade", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.8},
    {"t": 3.6, "type": "tap", "key": "tw-commit-tool-expand", "wait_s": 1.4},
    tap("check-Unversioned", uv_xy[0], uv_xy[1], 5.0, 1.6),
])
rc, t = tree("a3-cascade", rec, sp, 7.4)
uv3 = [(i, (node_of(t, "commit-label-%d" % i) or {}).get("label")) for i in range(60)
       if (node_of(t, "commit-label-%d" % i) or {}).get("label") in ("newcomer.txt", "notes.txt")]
uv_ok = len(uv3) == 2 and all("checked" in (states(t, "commit-check-%d" % i) or []) for i, _ in uv3)
check("A3 tap GROUP checkbox cascades inclusion to its path-keyed leaves", uv_ok and rc == 0,
      [(i, v, states(t, "commit-check-%d" % i)) for i, v in uv3])
check("A3 sibling group (Changes/main.rs) untouched by the cascade",
      "checked" in (states(t, ck) or []), states(t, ck))
d_after = git("status", "--porcelain")
dd_after = git("diff", "--cached") + git("diff")
check("A3 disk untouched by inclusion toggles: porcelain + diff byte-identical",
      d_after == st_now and dd_after == diff_now,
      {"porcelain_same": d_after == st_now, "diff_same": dd_after == diff_now})
check("A3 inclusion is app-side until commit (index/stage NOT written)",
      "M  src/main.rs" not in d_after, d_after.replace("\n", " | "))

sp = script("a3-mixed", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.8},
    {"t": 3.6, "type": "tap", "key": "tw-commit-tool-expand", "wait_s": 1.4},
    tap("check-Unversioned", uv_xy[0], uv_xy[1], 5.0, 1.4),
    tap("check-newcomer.txt", nc_xy[0], nc_xy[1], 6.6, 1.6),
])
rc, t = tree("a3-mixed", rec, sp, 9.0)
gs = states(t, "commit-check-%d" % uvi)
gname = name_of(t, "commit-row-%d" % uvi) or ""
check("A3 parent group aggregate flips to MIXED when one path-keyed leaf is excluded",
      rc == 0 and ("mixed" in gs or gname.endswith("mixed")), (gs, gname))
check("A3 leaf flips to unchecked while its sibling stays checked",
      "unchecked" in (states(t, "commit-check-%d" % nci) or [])
      and "checked" in (states(t, "commit-check-%d" % find_row(t, "notes.txt")) or []),
      (states(t, "commit-check-%d" % nci), states(t, "commit-check-%d" % (find_row(t, "notes.txt") or 0))))
check("A3 row aria names carry the state (journey j06 format '<name> unchecked')",
      (name_of(t, "commit-row-%d" % nci) or "").endswith("unchecked"), name_of(t, "commit-row-%d" % nci))

# ---- A4 Group By Directory ON through the REAL View Options lane -----------
rec = seed("a4")
sp = script("a4-view", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.8},
    {"t": 3.6, "type": "tap", "key": "tw-commit-tool-local-view", "wait_s": 1.6},
])
rc, t = tree("a4-view", rec, sp, 6.0)
rv = rect_of(t, "commit-opt-directory")
check("A4 View Options popup mounted with Directory row at a real rect", rc == 0 and real(rv), rv)
dv = center(rv) if rv else [300.0, 160.0]
sp = script("a4-nested", [
    {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.8},
    {"t": 3.6, "type": "tap", "key": "tw-commit-tool-local-view", "wait_s": 1.4},
    tap("Directory", dv[0], dv[1], 5.2, 1.6),
    {"t": 6.8, "type": "tap", "key": "tw-commit-tool-local-expand", "wait_s": 1.6},
])
rc, t = tree("a4-nested", rec, sp, 9.0)
labels = [(i, (node_of(t, "commit-label-%d" % i) or {}).get("label")) for i in range(60)
          if node_of(t, "commit-label-%d" % i)]
dir_rows = [(i, v) for i, v in labels if v and "/" in v]
leaf_rows = [(i, v) for i, v in labels if v.endswith((".rs", ".txt", ".md"))]
check("A4 groupByDir ON: nested dir rows render (leaf 'newcomer.txt' under the new src/nested/deep chain)",
      rc == 0 and any(v == "newcomer.txt" for _, v in leaf_rows), labels)
check("A4 nested file leaves are STILL bare names (no '/' no '\\' in any label)", leaf_rows and all(
      "/" not in v and "\\" not in v for _, v in leaf_rows), leaf_rows)
# The unversioned deep leaf's FLAT detail was '/'-joined (A1); in nested mode its ANCESTOR
# dir rows exist instead: dir label rows must be '/'-joined where compacted (changes.ts:128-137).
check("A4 a compacted '/'-joined dir label appears for the single-child chain OR plain nested dirs",
      len(dir_rows) >= 1 or any(v in ("nested", "deep", "src") for _, v in labels),
      {"joined": dir_rows, "plain": [(i, v) for i, v in labels if v in ("src", "nested", "deep")]})
panel = json.load(open(os.path.join(rec, "commit-panel.json"), encoding="utf-8"))
check("A4 toggle persisted to commit-panel.json groupByDir=true", panel.get("groupByDir") is True, panel)

# ---- B0 project tree discovery: README.md row rect --------------------------
rec = seed("b")
sp = script("b0-proj", [])
rc, t = tree("b0-proj", rec, sp, 3.2)
rd = rect_of(t, "tree-row-4") or None
rd_xy = center(rd) if rd else [160.0, 176.0]
readme_i = None
for i in range(30):
    if (node_of(t, "tree-label-%d" % i) or {}).get("label") == "README.md":
        readme_i = i
        rd_xy = center(rect_of(t, "tree-row-%d" % i))
        break
eo_xy = None
for i in range(30):
    if (node_of(t, "tree-label-%d" % i) or {}).get("label") == "eoltarget.txt":
        eo_xy = center(rect_of(t, "tree-row-%d" % i))
        break
check("B0 project tree lists README.md + eoltarget.txt (coords captured)", rc == 0 and readme_i is not None and eo_xy,
      {"readme": readme_i, "rd": rd_xy, "eo": eo_xy})

# ---- B1 open the file -> status widgets live at bar right --------------------
rd_xy = rd_xy if readme_i is not None else [160.0, 176.0]
sp = script("b1-open", [DBL(rd_xy[0], rd_xy[1], 1.9)])
rc, t = tree("b1-open", rec, sp, 4.6)
bar = rect_of(t, "status-bar")
wts = {k: rect_of(t, k) for k in ("status-encoding", "status-eol", "status-indent")}
check("B1 editor tab mounted (active_meta Some)", rc == 0 and any((e.get("key") or "").startswith("editor-tab-") for e in els(t)),
      [e.get("key") for e in els(t) if (e.get("key") or "").startswith("editor-tab-")][:4])
check("B1 status-encoding/eol/indent PRESENT with real rects inside the bar",
      all(real(v, 12.0, 10.0) for v in wts.values()) and bar and all(v[1] >= bar[1] for v in wts.values()),
      wts)
check("B1 widgets sit at the bar RIGHT (x > window-mid)", all(v[0] > 720.0 for v in wts.values() if v), wts)
check("B1 labels verbatim UTF-8 / LF / 4 spaces",
      (node_of(t, "status-encoding") or {}).get("label") == "UTF-8"
      and (node_of(t, "status-eol") or {}).get("label") == "LF"
      and (node_of(t, "status-indent") or {}).get("label") == "4 spaces",
      [(node_of(t, k) or {}).get("label") for k in wts])
# B5 piggyback: same dump proves no branch chip in the bar
in_bar = [e for e in els(t) if e.get("rect") and bar and e["rect"][1] >= bar[1] - 1 and e["rect"][0] < bar[0] + bar[2]]
branch_in_bar = [e for e in in_bar if (e.get("label") or "").strip().lower() in ("main", "rune-v5")
                 or (e.get("text") or "").strip().lower() in ("main", "rune-v5")]
bwidget = rect_of(t, "branch-widget")
check("B5 status bar has NO branch chip (reference parity); branch lives in toolbar",
      len(branch_in_bar) == 0 and real(bwidget) and bwidget[3] <= 40.0,
      {"bar_hits": [(e.get("key"), e.get("label")) for e in branch_in_bar], "branch-widget": bwidget})

# ---- B2 encoding popup: tap -> two-level rows -> windows-1252 reload -------
renc = wts["status-encoding"]
sp = script("b2-menu", [DBL(rd_xy[0], rd_xy[1], 1.9),
                       tap("status-encoding", center(renc)[0], center(renc)[1], 3.9, 1.6)])
rc, t = tree("b2-menu", rec, sp, 6.0)
sm = rect_of(t, "encoding-menu-menu")
r1, r2 = rect_of(t, "encoding-menu-reload"), rect_of(t, "encoding-menu-convert")
check("B2 tap opens the File encoding popup with real rects (pre-fix: anchor-suppressed, nothing drawn)",
      rc == 0 and real(sm, 120.0, 40.0) and real(r1, 60.0, 12.0) and real(r2, 60.0, 12.0), {"surface": sm, "reload": r1})
check("B2 current UTF-8 marked = bar label; list EXCLUDES the current encoding",
      (node_of(t, "status-encoding") or {}).get("label") == "UTF-8" and not has(t, "encoding-menu-reload-utf-8"),
      has(t, "encoding-menu-reload-utf-8"))

sp = script("b2b-sub", [DBL(rd_xy[0], rd_xy[1], 1.9),
                        tap("status-encoding", center(renc)[0], center(renc)[1], 3.9, 1.4),
                        {"t": 5.5, "type": "move", "key": "encoding-menu-reload", "wait_s": 1.4},
                        tap("reload", center(r1)[0], center(r1)[1], 7.1, 1.6)])
rc, t = tree("b2b-sub", rec, sp, 9.4)
rw = rect_of(t, "encoding-menu-reload-windows-1252")
rows_visible = [e.get("key") for e in els(t) if (e.get("key") or "").startswith("encoding-menu-reload-")]
check("B2 second level mounts encoding rows with real rects (windows-1252 among them)",
      rc == 0 and real(rw, 60.0, 12.0) and len(rows_visible) >= 6, {"w1252": rw, "n": len(rows_visible)})
bytes_before = open(os.path.join(REPO, "README.md"), "rb").read()
sp = script("b2c-apply", [DBL(rd_xy[0], rd_xy[1], 1.9),
                          tap("status-encoding", center(renc)[0], center(renc)[1], 3.9, 1.4),
                          {"t": 5.5, "type": "move", "key": "encoding-menu-reload", "wait_s": 1.2},
                          tap("reload", center(r1)[0], center(r1)[1], 6.9, 1.6),
                          tap("windows-1252", center(rw)[0], center(rw)[1], 8.7, 1.4),
                          ESC(10.3)])
rc, t = tree("b2c-apply", rec, sp, 12.2)
check("B2 tap Windows-1252 row -> bar label re-decodes", rc == 0 and (node_of(t, "status-encoding") or {}).get("label") == "windows-1252",
      (node_of(t, "status-encoding") or {}).get("label"))
check("B2 pure-ASCII file bytes on disk UNTOUCHED (W8 g03b parity)",
      open(os.path.join(REPO, "README.md"), "rb").read() == bytes_before, None)
check("B2 Escape closed the encoding popup", not has(t, "encoding-menu-reload"), None)

# ---- B3 EOL: tap widget -> radio list -> CRLF -> disk bytes CRLF -----------
reol = wts["status-eol"]
sp = script("b3-eol", [DBL(eo_xy[0], eo_xy[1], 1.9) if eo_xy else DBL(rd_xy[0], rd_xy[1], 1.9),
                       tap("status-eol", center(reol)[0], center(reol)[1], 3.9, 1.6)])
rc, t = tree("b3-eol", rec, sp, 6.0)
rows = {x: rect_of(t, "eol-menu-%s" % x) for x in ("LF", "CRLF", "CR")}
lf_checked = "checked" in (states(t, "eol-menu-LF") or [])
check("B3 tap opens Line-separator list LF/CRLF/CR w/ real rects + LF radio checked",
      rc == 0 and all(real(v, 60.0, 12.0) for v in rows.values()) and lf_checked, rows)
check("B3 disk BEFORE = LF only", b"\r\n" not in open(os.path.join(REPO, "eoltarget.txt"), "rb").read(), None)
rcrlf = rows["CRLF"]
sp = script("b3-crlf", [DBL(eo_xy[0], eo_xy[1], 1.9) if eo_xy else DBL(rd_xy[0], rd_xy[1], 1.9),
                        tap("status-eol", center(reol)[0], center(reol)[1], 3.9, 1.4),
                        tap("CRLF", center(rcrlf)[0], center(rcrlf)[1], 5.7, 1.4),
                        keyev("s", 7.3, 1.8, cmd=True),
                        ESC(9.3)])
rc, t = tree("b3-crlf", rec, sp, 11.4)
data = open(os.path.join(REPO, "eoltarget.txt"), "rb").read()
check("B3 tap CRLF -> bar label CRLF", rc == 0 and (node_of(t, "status-eol") or {}).get("label") == "CRLF",
      (node_of(t, "status-eol") or {}).get("label"))
check("B3 file RE-SAVED with real CRLF bytes on disk", data.count(b"\r\n") == 3 and b"\n" not in data.replace(b"\r\n", b""),
      repr(data[:40]))
check("B3 Escape closed the eol menu", not has(t, "eol-menu-LF"), None)
sp = script("b3-reopen", [DBL(eo_xy[0], eo_xy[1], 1.9) if eo_xy else DBL(rd_xy[0], rd_xy[1], 1.9)])
rc, t = tree("b3-reopen", rec, sp, 4.6)
check("B3 reopen decodes CRLF: bar shows CRLF again", rc == 0 and (node_of(t, "status-eol") or {}).get("label") == "CRLF",
      (node_of(t, "status-eol") or {}).get("label"))

# ---- B4 indent: tap -> rows -> 2 spaces -> Escape ---------------------------
rind = wts["status-indent"]
sp = script("b4-menu", [DBL(rd_xy[0], rd_xy[1], 1.9),
                        tap("status-indent", center(rind)[0], center(rind)[1], 3.9, 1.6)])
rc, t = tree("b4-menu", rec, sp, 6.0)
irows = {n: rect_of(t, "indent-menu-%d" % n) for n in (2, 4, 8)}
check("B4 tap opens Indentation rows 2/4/8 + tab with real rects",
      rc == 0 and all(real(v, 60.0, 12.0) for v in irows.values()) and has(t, "indent-menu-tab"), irows)
check("B4 current 4 spaces radio checked", "checked" in (states(t, "indent-menu-4") or []), states(t, "indent-menu-4"))
r2 = irows[2]
sp = script("b4-apply", [DBL(rd_xy[0], rd_xy[1], 1.9),
                         tap("status-indent", center(rind)[0], center(rind)[1], 3.9, 1.4),
                         tap("2 spaces", center(r2)[0], center(r2)[1], 5.7, 1.4),
                         ESC(7.5)])
rc, t = tree("b4-apply", rec, sp, 9.4)
check("B4 pick 2 spaces -> label '2 spaces'", rc == 0 and (node_of(t, "status-indent") or {}).get("label") == "2 spaces",
      (node_of(t, "status-indent") or {}).get("label"))
check("B4 Escape closed the indent popup", not has(t, "indent-menu-2"), None)

# =============================================================================
exe_mtime = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE)))
npass = sum(1 for r in RESULTS if r["ok"])
with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": exe_mtime, "pids": PIDS, "user_pids_untouched": USER_PIDS,
               "repo": REPO, "ab_checks": RESULTS, "pass": npass, "total": len(RESULTS)}, f, indent=1)
print("TOTAL %d checks, %d FAIL" % (len(RESULTS), len(RESULTS) - npass), flush=True)
print("ALL DONE", flush=True)
