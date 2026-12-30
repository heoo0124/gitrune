# hf22 step8: post-swap release sanity on the NEW canonical release exe (rel23).
# Two legs, own PIDs only (never touch window 10852):
#  A) editor find lanes: double-click tree-row-2 -> Ctrl+F "value" -> Enter -> dump at t=11
#     expect role=mark fills #fee6b1 x>=30 (light) + #fcd47e x==1 current + #c9e3ff x==1 stand-in
#  B) git view regression: tap tree-row-0 (select) -> stripe-button-git ->
#     expect git-tab pill #e3ebfe + selected tree row blur lane #e9eaee (tree keeps state
#     while host focus is on git tabs)
import json, os, shutil, subprocess, time

OUT = os.path.join(os.environ["TEMP"], "v5h22", "sanity")
os.makedirs(OUT, exist_ok=True)
EXE = r"E:\rust-target\release\gitrune-desktop.exe"
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "es-demo")
PIDS = []


def seed(tag):
    rec = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
        json.dump([{"path": SHOP.replace("\\", "/"), "name": "es-demo",
                    "openedAtMs": time.time() * 1000, "branch": "main"}], f)
    return rec


def run(tag, steps, at):
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    tp = os.path.join(OUT, tag + ".tree.json")
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = seed(tag)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240",
            "--tree", tp, "--snap", os.path.join(OUT, tag + ".png"),
            "--open", SHOP, "--script", sp]
    with open(os.path.join(OUT, tag + ".err.txt"), "w", encoding="utf-8") as e:
        p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=e, env=env)
        PIDS.append(p.pid)
        rc = p.wait(timeout=200)
    print("== %s rc=%s tree=%s" % (tag, rc, os.path.exists(tp)), flush=True)
    return tp, rc


OPENFILE = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}]
FIND = OPENFILE + [
    {"t": 4.0, "type": "key", "name": "f", "cmd": True, "wait_s": 1.0},
    {"t": 5.2, "type": "type", "text": "value", "wait_s": 1.2},
    {"t": 6.6, "type": "key", "name": "Enter", "wait_s": 1.4},
]
tpA, rcA = run("sanity-h1", FIND, 11.0)

# leg B: select a tree row, then move app focus into the git tool window (tree blurs)
GB = [{"t": 2.0, "type": "tap", "key": "tree-row-0", "wait_s": 1.2},
      {"t": 3.6, "type": "tap", "key": "stripe-button-git", "wait_s": 2.2}]
tpB, rcB = run("sanity-h2", GB, 8.0)

rows = []


def add(cid, desc, detail, ok):
    rows.append({"id": cid, "desc": desc, "detail": detail, "verdict": "PASS" if ok else "FAIL"})
    print("%-6s %-56s %s" % ("PASS" if ok else "FAIL", desc, detail), flush=True)


from collections import Counter

if rcA == 0:
    j = json.load(open(tpA, encoding="utf-8"))
    fills = Counter(e["fill"] for e in j["elements"] if e.get("role") == "mark")
    plain = fills.get("#fee6b1ff", 0)
    cur = fills.get("#fcd47eff", 0)
    dim = fills.get("#c9e3ffff", 0)
    add("S1", "release light find 'value': plain match lanes #fee6b1 x>=30",
        "plain=%d (all marks=%s)" % (plain, dict(fills)), plain >= 30)
    add("S2", "release: current-match lane #fcd47e x==1", "current=%d" % cur, cur == 1)
    add("S3", "release: pane-blur stand-in #c9e3ff x==1 coexists in same frame",
        "standin=%d" % dim, dim == 1)
    foc = [e.get("key") for e in j["elements"] if e.get("focused")]
    add("S4", "release: find input owns focus (blur half of pane gate active)",
        "focused=%s" % foc, "input" in foc)
else:
    add("S0", "sanity leg A rc", "rc=%s" % rcA, False)

if rcB == 0:
    j2 = json.load(open(tpB, encoding="utf-8"))
    pills = {e.get("key"): e.get("fill") for e in j2["elements"]
             if (e.get("key") or "").startswith("git-tab-")}
    add("S5", "git view opens: git-tab pill #e3ebfe (hf17a tab-selected regression)",
        "pills=%s" % pills, "#e3ebfeff" in pills.values())
    row0 = next((e for e in j2["elements"] if e.get("key") == "tree-row-0"), None)
    tf = row0.get("fill") if row0 else None
    # selected row while the tree host is blurred -> inactive lane; active #d0dffe would
    # also pass as "lane present" but we pin the hf19 blur spec here
    # run-1 oracle bug (archived in results-release-sanity-run1-oraclebug.json): demanded
    # a11y states['selected']; this dump path leaves states absent while the FILL is exactly
    # the hf19 blur spec -> gate on the lane fill.
    add("S6", "tree blur lane: tree-row-0 on inactive spec #e9eaee (selected row, blurred host)",
        "row0=%s" % tf, tf == "#e9eaeeff")
else:
    add("S0b", "sanity leg B rc", "rc=%s" % rcB, False)

nfail = sum(1 for r in rows if r["verdict"] == "FAIL")
res = {"exe": EXE, "exe_mtime": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE))),
       "exe_bytes": os.path.getsize(EXE), "version": "gitrune-desktop 0.5.0-alpha1",
       "checks": len(rows), "fail": nfail, "rows": rows,
       "pids": PIDS, "never_pids": [10852]}
with open(os.path.join(OUT, "results-release-sanity.json"), "w", encoding="utf-8") as f:
    json.dump(res, f, indent=1, ensure_ascii=False)
print("== SUMMARY checks=%d FAIL=%d pids=%s ==" % (len(rows), nfail, PIDS))
