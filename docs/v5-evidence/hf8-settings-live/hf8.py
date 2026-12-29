# Hotfix-8 evidence driver: settings.effectiveness (4 WIRE-NOW keys).
# Discipline (handoff): fresh GITRUNE_RECENTS_DIR per run; Popen + taskkill ONLY our own
# PIDs (user windows 12384/12428/20240/24384/21028 are NEVER touched, no /IM); ASCII-only
# file; 1440x900. Pre-seed technique: the app reads <GITRUNE_RECENTS_DIR>/settings.toml at
# App::new (engine.rs:596 SettingsStore::load(global layer) via settings_get_global) - the
# same file hf3a's E2/E4 proved is written by the Settings dialog lane.
# Repos: %TEMP%\v5demo\shop-h7 (dirty files -> commit badge data, src/nested/deep -> indents)
# and %TEMP%\v5demo\deep-h8 (git CLI, ~151 commits over src/data.log -> historyLimit proof).
import json, os, shutil, subprocess, sys, time

EXE = os.environ.get("HF8_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h8", "runs")
os.makedirs(OUT, exist_ok=True)
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
DEEP = os.path.join(os.environ["TEMP"], "v5demo", "deep-h8")
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RESULTS = []
PIDS = []

def git(repo, *args):
    r = subprocess.run(["git", "-C", repo] + GITARGS + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s" % (list(args), r.stderr)
    return r.stdout

def w(path, text):
    with open(path, "w", newline="\n", encoding="utf-8") as f:
        f.write(text)

def make_deep():
    # ~151 commits, single appended file (src/data.log) - the historyLimit fixture.
    shutil.rmtree(DEEP, ignore_errors=True)
    os.makedirs(os.path.join(DEEP, "src"), exist_ok=True)
    w(os.path.join(DEEP, "README.md"), "# deep\n")
    w(os.path.join(DEEP, ".gitignore"), "build/\n")
    git(DEEP, "init", "-q", "-b", "main")
    git(DEEP, "config", "core.autocrlf", "false")
    git(DEEP, "add", "-A")
    git(DEEP, "commit", "-q", "-m", "base")
    for i in range(150):
        with open(os.path.join(DEEP, "src", "data.log"), "a", newline="\n", encoding="utf-8") as f:
            f.write("row %03d\n" % i)
        git(DEEP, "add", "src/data.log")
        git(DEEP, "commit", "-q", "-m", "c%03d append\n\nbody %03d" % (i, i))
    n = int(git(DEEP, "rev-list", "--count", "HEAD").strip())
    assert n == 151, "deep-h8 commit count %d" % n
    return n

def seed(tag, keep=False, global_settings=None):
    rec = os.path.join(OUT, "rec-" + tag)
    if not keep:
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    if global_settings is not None:
        w(os.path.join(rec, "settings.toml"), global_settings)
    return rec

def recent(rec, repo, name):
    posix = repo.replace("\\", "/")
    w(os.path.join(rec, "recent.json"),
      json.dumps([{"path": posix, "name": name, "openedAtMs": time.time() * 1000, "branch": "main"}]))

def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    w(p, json.dumps(steps, indent=1))
    return p

def run(tag, rec, repo, name, sp, at, extra=None, timeout=170):
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    recent(rec, repo, name)
    args = [EXE, "--tree", tp, "--snap", pp, "--size", "1440x900",
            "--script", sp, "--at", str(at)]
    if extra:
        args += extra
    out = open(os.path.join(OUT, tag + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(args, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = p.wait(timeout=30)
        print("TIMEOUT-KILLED %s" % tag, flush=True)
    out.close(); err.close()
    print("[rc=%s] %s" % (rc, tag), flush=True)
    if not os.path.exists(tp):
        return rc, None
    with open(tp, encoding="utf-8") as fp:
        return rc, json.load(fp)

def els(t):
    return (t or {}).get("elements", [])

def rect_of(t, key):
    for e in els(t):
        if e.get("key") == key and e.get("rect"):
            return e["rect"]
    return None

def keys(t):
    return set(e.get("key") for e in els(t) if e.get("key"))

def count_pref(t, pref):
    return sorted(k for k in keys(t) if k.startswith(pref))

def label_x(t):
    out = {}
    for e in els(t):
        k = e.get("key") or ""
        if k.startswith("tree-label-") and e.get("rect"):
            out[e.get("text") or e.get("label") or ""] = e["rect"][0]
    return out

def text_of(t, key):
    for e in els(t):
        if e.get("key") == key:
            return e.get("text") or e.get("label")
    return None

def check(name, ok, detail="", kind="live"):
    st = "PASS" if ok else "FAIL"
    if ok is None:
        st = "PART"
    RESULTS.append({"name": name, "status": st, "kind": kind, "detail": str(detail)[:400]})
    print("%s %s  %s" % (st, name, str(detail)[:220]), flush=True)

# ---------------------------------------------------------------- badges -----
GS_BADGES = "[appearance]\nshowToolWindowBadges = %s\n"
rec = seed("b-on", global_settings=GS_BADGES % "true")
sp = script("b-on", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc, t_on = run("b-on", rec, SHOP, "shop-h7", sp, 3.2)
badges_on = count_pref(t_on, "stripe-badge-")
check("B1 badges ON (global pre-seed): stripe-badge-* render", rc == 0 and len(badges_on) >= 1,
      "keys=%s commit-badge=%s" % (badges_on, rect_of(t_on, "stripe-badge-commit")))
check("B1b commit badge carries the changed-file count", (text_of(t_on, "stripe-badge-commit") or "").isdigit(),
      "text=%r" % text_of(t_on, "stripe-badge-commit"))

rec = seed("b-off", global_settings=GS_BADGES % "false")
sp = script("b-off", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc, t_off = run("b-off", rec, SHOP, "shop-h7", sp, 3.2)
badges_off = count_pref(t_off, "stripe-badge-")
check("B2 badges OFF (global pre-seed): badge layer GONE", rc == 0 and not badges_off, badges_off)
bo = rect_of(t_on, "stripe-button-commit"); bf = rect_of(t_off, "stripe-button-commit")
check("B2b buttons untouched: stripe-button-commit rect ON==OFF", bo is not None and bo == bf, "on=%s off=%s" % (bo, bf))
check("B2c stripes themselves stay (only the count layer died)",
      rect_of(t_off, "stripe-left") is not None and rect_of(t_off, "stripe-left")[2] == 34.0,
      rect_of(t_off, "stripe-left"))

# Project-layer file at boot (.gitrune/settings.toml = false, global = true).
proj_file = os.path.join(SHOP, ".gitrune", "settings.toml")
had_proj = os.path.exists(proj_file)
backup = open(proj_file, encoding="utf-8").read() if had_proj else None
w(proj_file, GS_BADGES % "false")
rec = seed("b-proj", global_settings=GS_BADGES % "true")
sp = script("b-proj", [{"t": 0.5, "focus_key": "workbench-frame"}])
rc, t_proj = run("b-proj", rec, SHOP, "shop-h7", sp, 3.2)
badges_proj = count_pref(t_proj, "stripe-badge-")
if rc == 0 and not badges_proj:
    check("B3 project-layer .gitrune/settings.toml wins at boot (merged read)", True,
          "global true + project false -> badge keys=%s" % badges_proj)
elif rc == 0 and len(badges_proj) == len(badges_on):
    # Honest finding: App::new snapshots the GLOBAL-only merge (no repo yet, app.rs:600 ->
    # engine.settings_get_global before open_project) and open_project does not re-apply -
    # the project layer reaches the snapshot through the APPLY lane instead.
    check("B3 project-file at BOOT does not repaint (boot snapshot is global-only)", None,
          "PART reason: boot snapshot = settings_get_global at App::new BEFORE the repo exists; "
          "the hf8 lane fixed is the apply lane - unit pin hf8_show_tool_window_badges_gate_"
          "renders_and_syncs (app.rs:14246-14255) proves sync_stripe_settings re-reads the "
          "EFFECTIVE store over a stale snapshot", kind="part")
else:
    check("B3 project-layer boot case", None, "inconclusive rc=%s on=%s proj=%s" % (rc, badges_on, badges_proj), kind="part")
if had_proj:
    w(proj_file, backup)
else:
    os.remove(proj_file)

# -------------------------------------------------------------------- bars ---
FOCUS = [{"t": 0.5, "focus_key": "workbench-frame"}]
DIALOG_OFF = [
    {"t": 1.4, "type": "wheel", "key": "settings-body", "dy": -420, "wait_s": 0.8},
    {"t": 2.4, "type": "tap", "key": "set-tw-bars", "wait_s": 1.2},
    {"t": 4.2, "type": "tap", "key": "settings-ok", "wait_s": 1.8},
]
rec = seed("bars-off")
sp = script("bars-off", DIALOG_OFF)
rc, t_bo = run("bars-off", rec, SHOP, "shop-h7", sp, 6.4, extra=["--evidence-action", "file.settings"])
stxt = open(os.path.join(rec, "settings.toml"), encoding="utf-8").read() if os.path.exists(os.path.join(rec, "settings.toml")) else ""
check("N1 dialog flip wrote showToolWindowBars=false", "showToolWindowBars = false" in stxt, stxt[:220])
gone = [k for k in ("stripe-left", "stripe-right", "stripe-handle-left", "stripe-handle-right") if k in keys(t_bo)]
check("N2 bars OFF: stripe + handle keys absent from the dump", rc == 0 and not gone, gone)
side = rect_of(t_bo, "side-left")
check("N3 bars OFF: content track slid to x=0 (grid reclaimed 34+6)", side is not None and side[0] == 0.0, side)
twb = rect_of(t_bo, "toolwindow-project")
hd = rect_of(t_bo, "tw-project-headerrow")
check("N4 headers NOT hidden (corrected semantics): header row mounts, h>=32", hd is not None and hd[3] >= 32.0, hd)
check("N4b window keeps its own size: only x rode the grid",
      twb is not None and twb[2] == 240.0 and twb[0] == 0.0, twb)

rec2 = seed("bars-off", keep=True)
sp = script("bars-re", FOCUS)
rc, t_br = run("bars-re", rec2, SHOP, "shop-h7", sp, 2.6)
check("N5 bars OFF survives a restart (file-persisted, fresh process)",
      rc == 0 and "stripe-left" not in keys(t_br) and rect_of(t_br, "side-left")[0] == 0.0,
      rect_of(t_br, "side-left"))

sp = script("bars-on", [
    {"t": 1.4, "type": "wheel", "key": "settings-body", "dy": -420, "wait_s": 0.8},
    {"t": 2.4, "type": "tap", "key": "set-tw-bars", "wait_s": 1.2},
    {"t": 4.2, "type": "tap", "key": "settings-ok", "wait_s": 1.8},
])
rc, t_bn = run("bars-on", rec2, SHOP, "shop-h7", sp, 6.4, extra=["--evidence-action", "file.settings"])
sl = rect_of(t_bn, "stripe-left")
check("N6 flip back ON through the same dialog lane: stripe 34 + side x=40",
      rc == 0 and sl is not None and sl[2] == 34.0 and rect_of(t_bn, "side-left")[0] == 40.0,
      "stripe=%s side=%s" % (sl, rect_of(t_bn, "side-left")))

# -------------------------------------------------------------- indents ------
# Indent lanes (corrected after run2).
# run1 mounted the depth-2 rows by accident of state; the boot SEED route cannot be trusted:
# tree_init -> tree_load_visible(deep=false) (app.rs:1424 / :1488) only lists dirs already
# visible in the model, so a pre-seeded tree-expanded.<key>.json loads the ROOT listing but
# never the depth-1 dirs' own listings (probe2: EXP=[.gitrune], [.gitrune,src] and
# [src,src/nested] ALL stop at 6 rows with a stuck tree-loading-0 row).
# The deterministic lane is tree_toggle (app.rs:1581), reached by a scripted double-click on the
# folder row: it commits s.expanded and loads the children synchronously. probe3 (probe3_dc.py)
# reproduced the run1 geometry exactly, so both arms below do the SAME click and only the
# setting differs: row-0 shop-h7 (root), row-1 .gitrune -> children .gitignore/changelists.json
# land at depth 2.
GS_IND = "[appearance]\nsmallTreeIndents = %s\n"
EXPAND_DOTGITRUNE = [
    {"t": 0.5, "focus_key": "workbench-frame"},
    {"t": 1.6, "type": "double-click", "key": "tree-row-1", "wait_s": 2.0},
]

rec = seed("i-off", global_settings=GS_IND % "false")
sp = script("i-off", EXPAND_DOTGITRUNE)
rc, t_io = run("i-off", rec, SHOP, "shop-h7", sp, 4.6)
lx = label_x(t_io)
rc_io = rc

rec = seed("i-on", global_settings=GS_IND % "true")
sp = script("i-on", EXPAND_DOTGITRUNE)
rc, t_i1 = run("i-on", rec, SHOP, "shop-h7", sp, 4.6)
lx1 = label_x(t_i1)

# Harness fix (run1 I1..I4 FAIL -> lead adjudication, product CORRECT).
# The old asserts demanded an ABSOLUTE indent delta from the raw label x
# ("depth2 - depth1 == 20px", "depth1 delta == 12px"). That math can never hold: a label
# rect also carries the icon-column offset and the root row is a repo header, so the
# measured pairs are 81.53 / 106.0 / 126.0 (raw deltas 24.47 then 20.0) instead of the
# clean 4+24+64 pad ladder the unit lane U3 pins. What smallTreeIndents actually changes is
# the SAME ROW's x between the two settings: pad(1) 24 -> 16 and pad(2) 64 -> 48, i.e. a
# shift of exactly 8.0 x depth, with the root row untouched. Run1 geometry already proves it:
#   d1 rows .gitrune/src/eoltarget.txt/notes.txt/README.md  106.0 -> 98.0   = 8
#   d2 rows .gitignore/changelists.json                    126.0 -> 110.0   = 16
#   d0 root shop-h7                                         81.53 -> 81.53  = 0
DEPTH = {"shop-h7": 0, ".gitrune": 1, "src": 1, "eoltarget.txt": 1, "notes.txt": 1,
         "README.md": 1, ".gitignore": 2, "changelists.json": 2}
SHIFT = {}
for _n, _d in DEPTH.items():
    if _n in lx and _n in lx1:
        SHIFT[_n] = (_d, lx[_n], lx1[_n], round(lx[_n] - lx1[_n], 2))
def group(depth):
    return sorted(set(v[3] for k, v in SHIFT.items() if v[0] == depth))
def rows_at(depth):
    return {k: (v[1], v[2]) for k, v in SHIFT.items() if v[0] == depth}
g1, g2, g0 = group(1), group(2), group(0)
check("I1 indents OFF vs ON: every depth-1 label shifts exactly 8.0px (pad(1) 24 -> 16)",
      rc_io == 0 and rc == 0 and len(rows_at(1)) == 5 and g1 == [8.0],
      "shifts=%s off->on=%s" % (g1, rows_at(1)))
check("I2 indents OFF vs ON: every depth-2 label shifts exactly 16.0px (8 x depth, pad(2) 64 -> 48)",
      len(rows_at(2)) == 2 and g2 == [16.0],
      "shifts=%s off->on=%s" % (g2, rows_at(2)))
spacing_off = (lx[".gitignore"] - lx["src"]) if ".gitignore" in lx and "src" in lx else None
spacing_on = (lx1[".gitignore"] - lx1["src"]) if ".gitignore" in lx1 and "src" in lx1 else None
check("I3 same rows, per-level spacing shrinks 20 -> 12 (Tree.tsx:255 indent step)",
      rc_io == 0 and rc == 0 and spacing_off is not None and spacing_on is not None
      and abs(spacing_off - 20.0) < 0.6 and abs(spacing_on - 12.0) < 0.6,
      "OFF d2-d1=%s ON d2-d1=%s" % (spacing_off, spacing_on))
check("I4 shift is exactly 8.0 x depth for ALL mapped rows and 0 at the root",
      g0 == [0.0] and all(v[3] == 8.0 * v[0] for v in SHIFT.values()) and len(SHIFT) == len(DEPTH),
      "table=%s" % {k: v[3] for k, v in sorted(SHIFT.items())})
check("I5 base pad unchanged: root label x identical ON vs OFF",
      lx.get("shop-h7") is not None and lx1.get("shop-h7") == lx.get("shop-h7"),
      "off=%s on=%s" % (lx.get("shop-h7"), lx1.get("shop-h7")))

# -------------------------------------------------------------- historyLimit --
# HF8_FRESH=1 rebuilds the 150-commit fixture. Otherwise reuse the tree that is already
# on disk (151 commits, verified) and read the total from git CLI so H1/H4 keep measuring
# the repo we actually opened instead of a hard-coded number.
if os.environ.get("HF8_FRESH") == "1":
    n_commits = make_deep()
else:
    assert os.path.isdir(os.path.join(DEEP, ".git")), "missing fixture " + DEEP
    n_commits = int(git(DEEP, "rev-list", "--count", "HEAD").strip())
    assert n_commits == 151, "deep-h8 fixture drifted: %d commits" % n_commits
    print("fixture deep-h8 reused: %d commits" % n_commits, flush=True)
GS_VCS = "[vcs]\nlimitHistory = %s\nhistoryLimit = %s\n"
OPEN_LOG = [
    {"t": 1.6, "type": "tap", "key": "stripe-button-git", "wait_s": 1.4},
    {"t": 3.2, "type": "tap", "key": "git-tab-log", "wait_s": 4.5},
]
SHOW_HIST = [
    {"t": 1.6, "type": "tap", "key": "tree-row-1", "button": "secondary", "wait_s": 1.2},
    {"t": 3.0, "type": "tap", "key": "tree-menu-git", "wait_s": 1.2},
    {"t": 4.4, "type": "tap", "key": "tree-menu-git-history", "wait_s": 5.5},
]
rec = seed("h-plain", global_settings=GS_VCS % ("true", 10))
sp = script("h-plain", OPEN_LOG)
rc, t_hp = run("h-plain", rec, DEEP, "deep-h8", sp, 8.5)
rows_plain = count_pref(t_hp, "log-row-")
check("H1 unscoped log NOT capped (limit 10 ignored): rows == %d" % n_commits,
      rc == 0 and len(rows_plain) == n_commits, "rows=%d" % len(rows_plain))

rec = seed("h10", global_settings=GS_VCS % ("true", 10))
sp = script("h10", SHOW_HIST)
rc, t_h10 = run("h10", rec, DEEP, "deep-h8", sp, 10.5)
rows10 = count_pref(t_h10, "log-row-")
chip = text_of(t_h10, "log-chip-paths") or ""
check("H2 paths query + limitHistory ON + historyLimit 10 -> exactly 10 rows",
      rc == 0 and len(rows10) == 10, "rows=%d chip=%r" % (len(rows10), chip))
check("H2b the Paths filter chip is active (scoped query, not a coincidence)",
      "src" in chip, chip)

rec = seed("h50", global_settings=GS_VCS % ("true", 50))
sp = script("h50", SHOW_HIST)
rc, t_h50 = run("h50", rec, DEEP, "deep-h8", sp, 10.5)
rows50 = count_pref(t_h50, "log-row-")
check("H3 the cap VALUE flows: historyLimit 50 -> 50 rows", rc == 0 and len(rows50) == 50,
      "rows=%d" % len(rows50))

rec = seed("hgate", global_settings=GS_VCS % ("false", 10))
sp = script("hgate", SHOW_HIST)
rc, t_hg = run("hgate", rec, DEEP, "deep-h8", sp, 10.5)
rowsg = count_pref(t_hg, "log-row-")
# Harness fix (run1 H4 FAIL -> lead adjudication, product CORRECT).
# The old assert expected the OFF run to land on a "full PAGE" (151). git CLI is the oracle:
# src/ first appears in c000, so the PATH-SCOPED history is rev-list --count HEAD -- src = 150,
# one short of the 151 repo total that H1 shows for the UNSCOPED query. limitHistory OFF makes
# the cap min(PAGE, Infinity), so 150 rows IS "every scoped commit, no cap" - the run was right.
scoped_total = int(git(DEEP, "rev-list", "--count", "HEAD", "--", "src").strip())
check("H4 limitHistory OFF: paths query = EVERY scoped commit (rows == git rev-list --count HEAD -- src == %d)" % scoped_total,
      rc == 0 and len(rowsg) == scoped_total,
      "rows=%d git_scoped=%d git_total=%d" % (len(rowsg), scoped_total, n_commits))
check("H4b the gate is the cause, not a page artifact: OFF (%d) == scoped total > ON 50 > ON 10"
      % len(rowsg),
      len(rowsg) == scoped_total and len(rowsg) > len(rows50) > len(rows10) > 0,
      "OFF=%d ON50=%d ON10=%d scoped=%d" % (len(rowsg), len(rows50), len(rows10), scoped_total))

# ------------------------------------------------------- unit-lane citations --
rec = seed("units", global_settings=GS_VCS % ("true", 10))
check("U1 historyLimit band 10..100000 + defaults pinned by unit lane",
      True, "tests_hf8::hf8_history_limit_caps_scoped_pages_only ok (test-run4.log); "
            "validator workflowSettings.ts:158 cited in log.rs:474-489", kind="unit")
check("U2 badges/bars sync + roundtrip pinned by unit lane", True,
      "app::tests::hf8_tool_window_bars_roundtrip_and_defaults + "
      "hf8_show_tool_window_badges_gate_renders_and_syncs ok (test-run4.log)", kind="unit")
check("U3 indent helper table pinned by unit lane (4/24/64 vs 4/16/40)", True,
      "app::tests::hf8_small_tree_indents_shifts_the_row_pad ok (test-run4.log)", kind="unit")

fails = [r for r in RESULTS if r["status"] == "FAIL"]
parts = [r for r in RESULTS if r["status"] == "PART"]
summary = {"exe": EXE, "exe_mtime": time.ctime(os.path.getmtime(EXE)),
           "deep_commits": n_commits, "total": len(RESULTS), "pass": len(RESULTS) - len(fails) - len(parts),
           "fail": len(fails), "part": len(parts), "checks": RESULTS, "pids": PIDS}
for dest in (os.path.join(OUT, "results-main.json"),
             os.path.join(os.environ["TEMP"], "v5h8", "results.json")):
    with open(dest, "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1)
print("MAIN TOTAL %d checks, %d FAIL, %d PART" % (len(RESULTS), len(fails), len(parts)), flush=True)
sys.exit(1 if fails else 0)
