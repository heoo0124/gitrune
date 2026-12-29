# Hotfix-14 live dump evidence driver (lane: %TEMP%\v5h13\h13.py, docs/v5-evidence/metrics-audit/vm1.py).
# Discipline: fresh GITRUNE_RECENTS_DIR per scenario; Popen + taskkill OWN pids only; user
# window 24536 NEVER touched; NO git writes to E:\AIProjects\gitrune; demo repos =
# %TEMP%\v5demo\shop-h7 / shop-m12b (pristine — the app only writes its own .gitrune blobs).
# argv[1] = tag (before|after): the SAME driver runs against %TEMP%\v5h14\exe-before (03:48:10)
# and the fixed debug exe -> the before/after rect+radius delta table.
# Dump schema NOTE (probe_dump.py): `--tree` writes a FLAT `elements` list; each node carries
# `rect`, `radius`, `textStyle`, `key`... (hierarchy rides `path`), so radius IS observable live.
# Scenarios:
#   h14git  named stripes ON (vm1 R9 seed) + shop-m12b (merge graph): stripe git -> Log tab ->
#           #4 row pl 8 chain, #9 band 28/22 (+pill centring), #11 stripe label box 13.2.
#   h14body vcs.fetch on the invalid origin (vm1 R8 lane) -> failure balloon WITH body:
#           #12 body 13px + real wrap (card grew), toast radius 10, stack anchor 854, title lane 40.
#   h14rad  vcs.newBranch -> #10 dialog card radius 10 live (title-bar button stays 8), w 420 box
#           honest after the swap.
import json, os, re, shutil, subprocess, sys, time

EXE = os.environ.get("H14_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
TAG = sys.argv[1] if len(sys.argv) > 1 else "after"
BASE = os.path.join(os.environ["TEMP"], "v5h14")
OUT = os.path.join(BASE, "rec-" + TAG)
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
os.makedirs(OUT, exist_ok=True)
PIDS = []
ROWS = []
NAMED = "[appearance]\nshowToolWindowNames = true\n"


def seed(name, settings=""):
    rec = os.path.join(OUT, name)
    if os.path.exists(rec):
        shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec)
    with open(os.path.join(rec, "settings.toml"), "w", encoding="utf-8") as f:
        f.write("[general]\nreopenLastProject = false\n" + settings)
    return rec


def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    with open(p, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    return p


def run(name, repo, rec, sp, at, extra=None):
    tp = os.path.join(OUT, name + ".tree.json")
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--open", repo, "--script", sp]
    argv += extra or []
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec
    env["GITRUNE_VERSION"] = "088d395+h14-" + TAG
    out = open(os.path.join(OUT, name + ".out.txt"), "w", encoding="utf-8")
    err = open(os.path.join(OUT, name + ".err.txt"), "w", encoding="utf-8")
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    t0 = time.time()
    try:
        rc = p.wait(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
    out.close(); err.close()
    print("== %s/%s rc=%s tree=%s wall=%ss" % (TAG, name, rc, os.path.exists(tp),
                                               round(time.time() - t0, 1)), flush=True)
    return tp


def load(tp):
    return json.load(open(tp, encoding="utf-8-sig")) if tp and os.path.exists(tp) else None


def els(tree):
    return tree.get("elements") or []


def node(tree, key):
    for e in els(tree):
        if str(e.get("key") or "") == key:
            return e
    return None


def rect(tree, key):
    e = node(tree, key)
    r = e.get("rect") if e else None
    return [float(x) for x in r] if r else None


def radius(tree, key):
    e = node(tree, key)
    v = e.get("radius") if e else None
    return float(v) if v is not None else None


def tstyle(tree, key):
    e = node(tree, key)
    return e.get("textStyle") if e else None


def keyset(tree):
    return set(str(e.get("key") or "") for e in els(tree))


def chk(name, expect, got, tol=0.75, cite=""):
    ok = got is not None and abs(got - expect) <= tol
    ROWS.append({"check": name, "expect": expect, "got": got, "ok": ok, "cite": cite})
    print("%-52s expect %-8s got %-12s %s  %s" % (name, expect, got,
          "PASS" if ok else "FAIL", cite), flush=True)
    return ok


def chkname(name, ok, detail, cite=""):
    ROWS.append({"check": name, "expect": True, "got": detail, "ok": bool(ok), "cite": cite})
    print("%-52s %s  (%s)  %s" % (name, "PASS" if ok else "FAIL", detail, cite), flush=True)


print("exe:", EXE, "mtime:",
      time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))), flush=True)

# ---- 1: git window, named stripes ON, Log tab (shop-m12b carries the merge graph) ----
sp = script("h14git", [
    {"t": 1.8, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2},
    {"t": 4.6, "type": "tap", "key": "git-tab-log", "wait_s": 6.0},
])
t = load(run("h14git", os.path.join(DEMO, "shop-m12b"), seed("git", NAMED), sp, 13.0))
if t:
    strip = rect(t, "git-tabs")
    if strip:
        chk("git: strip band h", 28.0, strip[3], cite="Tabs.module.css:15 .compact 28 (AUDIT #9)")
    tab = rect(t, "git-tab-log")
    if tab and strip:
        chk("git: tab pill h", 22.0, tab[3], cite="css:34-36 calc(28-6), min 22 (AUDIT #9)")
        chk("git: pill centre inset", 3.0, tab[1] - strip[1], cite="(28-22)/2 items_center")
    row0 = rect(t, "log-row-0")
    graph = rect(t, "log-graph-0")
    subj = rect(t, "log-subject-0")
    if row0 and graph:
        chk("log: graph cell left pad", 8.0, graph[0] - row0[0], tol=0.6,
            cite="GitLog.module.css:185 padding 0 8px -> graph inside (AUDIT #4)")
    if graph and subj:
        chk("log: subject after graph gap", 8.0, subj[0] - (graph[0] + graph[2]), tol=0.75, cite="flex gap 8 :184")
    r1 = rect(t, "log-row-1")
    if row0 and r1:
        chk("log: row pitch stays 26", 26.0, r1[1] - row0[1], cite="headline rows 26/pitch 26 EXACT")
    au = rect(t, "log-col-author-0")
    da = rect(t, "log-col-date-0")
    if au:
        chk("log: author col w", 130.0, au[2], cite="css :260 col lane 130")
    if da:
        chk("log: date col w", 120.0, da[2], cite="css :266 col lane 120")
    lab = rect(t, "stripe-label-project")
    lts = tstyle(t, "stripe-label-project")
    btn = rect(t, "stripe-button-project")
    if lts:
        chk("stripe: label line box", 13.2, float(lts.get("lineHeight") or 0), tol=0.01,
            cite="11 x 1.2 ToolWindows.module.css:290-292 (AUDIT #11)")
    if lab:
        chk("stripe: label rect h", 13.2, lab[3], tol=0.15, cite="laid-out box snaps 1/64pt")
    if btn:
        chk("stripe: named button w", 56.0, btn[2], cite="STRIPE_DEFAULT 56 unchanged")
    n_rows = len(set(k for k in keyset(t) if re.match(r"^log-row-\d+$", k)))
    chkname("log: rows loaded (>=5)", n_rows >= 5, "%d rows" % n_rows, cite="merge repo shop-m12b")
    # #13 tree icon->label: the project tree is up in the same window (row 1 = first child row).
    ic = rect(t, "tree-icon-1")
    lb = rect(t, "tree-label-1")
    if ic and lb:
        chk("tree: icon->label effective gap", 6.0, lb[0] - (ic[0] + ic[2]), tol=0.6,
            cite="Tree.module.css:50 gap 4 + :123 .icon mr 2 (AUDIT #13)")
else:
    chk("git tree present", 1, None, cite="driver")

# ---- 2: balloon body font/wrap + toast radius (vm1 R8 lane: vcs.fetch vs a DEAD remote) ----
# shop-h7 has no remote (fetch "succeeds" with a short progress body), so run against a SEEDED
# COPY under %TEMP%\v5h14 (never the demo pristine, never the project repo): origin.invalid URL ->
# the engine's long stderr lands as the balloon body (app.rs Err lane Request::vcs(Error).body(e)).
BADREPO = os.path.join(BASE, "repo-badremote")
if not os.path.exists(BADREPO):
    shutil.copytree(os.path.join(DEMO, "shop-h7"), BADREPO)
    subprocess.run(["git", "-C", BADREPO, "remote", "add", "origin",
                    "https://origin.invalid/shop.git"], check=True, capture_output=True)
sp = script("h14body", [
    {"t": 1.6, "type": "tap", "key": "workbench-frame", "wait_s": 0.8},
])
t = load(run("h14body", BADREPO, seed("body"), sp, 20.0,
             extra=["--evidence-action", "vcs.fetch", "--notice-fade-ms", "120000"]))
if t:
    stack = rect(t, "notif-stack")
    ids = sorted(set(int(m.group(1)) for m in
                     (re.match(r"^balloon-(\d+)-body$", k) for k in keyset(t)) if m))
    chkname("balloon: body-bearing notification adopted", bool(ids), "ids=%s" % (ids or "none"),
            cite="vm1 R8 fetch-failure lane (error = sticky balloon)")
    if ids and stack:
        chk("balloon: stack bottom anchor", 854.0, stack[1] + stack[3], tol=0.5, cite="g19 900-30-16 (ma test)")
        bid = ids[0]
        body = rect(t, "balloon-%d-body" % bid)
        card = rect(t, "balloon-%d" % bid)
        title = rect(t, "balloon-%d-title" % bid)
        ts = tstyle(t, "balloon-%d-body" % bid) or {}
        if ts:
            chk("balloon: body font size", 13.0, float(ts.get("size") or 0), tol=0.01,
                cite="Feedback.module.css:171 --fs-ui 13 (AUDIT #12)")
        if body and ts:
            lh = float(ts.get("lineHeight") or 20.0)
            lines = body[3] / lh
            chkname("balloon: body wraps >=3 lines @13", lines >= 2.5,
                    "h=%s lh=%s -> %.2f lines" % (body[3], lh, lines),
                    cite="kit wrap lane on (.toastBody wraps, css :171-180)")
        if card:
            chkname("balloon: card grew past the 11px single-line era", card[3] > 88.0,
                    "card h=%s" % card[3], cite="68/84 was the clipped one-line box (hf6 era)")
            chk("balloon: toast radius", 10.0, radius(t, "balloon-%d" % bid), tol=0.01,
                cite="css:127 --radius-popup-large 10 (AUDIT #10 toast row)")
        if title and card:
            chk("balloon: title x lane", 40.0, title[0] - card[0], tol=0.6, cite="pad14+icon16+gap10 EXACT")
    elif stack:
        chk("balloon: stack bottom anchor", 854.0, stack[1] + stack[3], tol=0.5, cite="g19")
else:
    chk("body tree present", 1, None, cite="driver")

# ---- 3: dialog card radius lane + geometry honest (vcs.newBranch evidence) ----
sp = script("h14rad", [
    {"t": 1.6, "type": "tap", "key": "workbench-frame", "wait_s": 0.8},
])
t = load(run("h14rad", os.path.join(DEMO, "shop-h7"), seed("rad"), sp, 7.0,
             extra=["--evidence-action", "vcs.newBranch"]))
if t:
    card = rect(t, "new-branch-card")
    if card:
        chk("dialog: new-branch card w", 420.0, card[2], cite="ma #1 width stayed (radius-only, AUDIT #10)")
        chk("dialog: card centred x", 720.0, card[0] + card[2] / 2.0, tol=1.0, cite="1440/2 box honest")
        chk("dialog: card radius", 10.0, radius(t, "new-branch-card"), tol=0.01,
            cite="--radius-dialog 10 live (tokens.css:270, AUDIT #10)")
        fld = rect(t, "new-branch-name")
        if fld:
            chk("dialog: field w = card - 2*pad", 388.0, fld[2], tol=1.0, cite="padding 16 lane unaffected")
        chk("dialog: gear button radius stays 8", 8.0, radius(t, "gear-button"), tol=0.01,
            cite="title-bar popup lane NOT moved (tokens.css:268)")
    else:
        chk("dialog: card mounted", 420.0, None, cite="vcs.newBranch evidence lane")
else:
    chk("rad tree present", 1, None, cite="driver")

with open(os.path.join(BASE, "runs-%s.json" % TAG), "w", encoding="utf-8") as f:
    json.dump({"exe": EXE, "exe_mtime": os.path.getmtime(EXE), "pids": PIDS}, f, indent=1)
npass = sum(1 for r in ROWS if r["ok"])
with open(os.path.join(BASE, "results-%s.json" % TAG), "w", encoding="utf-8") as f:
    json.dump({"tag": TAG, "rows": ROWS, "pass": npass, "total": len(ROWS)}, f, indent=1)
print("SUMMARY %s %d/%d" % (TAG, npass, len(ROWS)), flush=True)
print("ALL DONE", flush=True)
