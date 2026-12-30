# Calibration probe: how does the --tree dump report a HOVERED vs SELECTED vs idle row?
# Opens shop-h7, selects tree row 1, hovers tree row 3, dumps. Own-PID kill only.
import json, os, shutil, subprocess, sys, time

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "out")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
os.makedirs(OUT, exist_ok=True)
PIDS = []

rec = os.path.join(OUT, "rec-probe")
shutil.rmtree(rec, ignore_errors=True)
os.makedirs(rec)
with open(os.path.join(rec, "recent.json"), "w", encoding="utf-8") as f:
    json.dump([{"path": SHOP.replace("\\", "/"), "name": "shop-h7",
                "openedAtMs": time.time() * 1000, "branch": "main"}], f)

steps = [
    {"t": 1.8, "type": "tap", "key": "tree-row-1", "wait_s": 0.8},
    {"t": 3.0, "type": "move", "key": "tree-row-3", "wait_s": 0.8},
]
sp = os.path.join(OUT, "probe.script.json")
with open(sp, "w", encoding="utf-8") as f:
    json.dump(steps, f, indent=1)

tp = os.path.join(OUT, "probe.tree.json")
if os.path.exists(tp):
    os.remove(tp)
argv = [EXE, "--size", "1440x900", "--at", "6.0", "--fps", "240", "--tree", tp,
        "--open", SHOP, "--script", sp]
env = dict(os.environ)
env["GITRUNE_RECENTS_DIR"] = rec
with open(os.path.join(OUT, "probe.out.txt"), "w") as out, open(os.path.join(OUT, "probe.err.txt"), "w") as err:
    p = subprocess.Popen(argv, stdout=out, stderr=err, env=env)
    PIDS.append(p.pid)
    try:
        rc = p.wait(timeout=90)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
        rc = "TIMEOUT"
print("rc", rc, "tree", os.path.exists(tp))
if os.path.exists(tp):
    j = json.load(open(tp, encoding="utf-8"))
    print("pointer", j.get("pointer"))
    for e in j["elements"]:
        if "tree-row" in (e.get("path") or ""):
            keep = {k: e[k] for k in ("path", "rect", "fill", "hover", "opacity", "focused",
                                       "focusVisible", "disabled", "selection", "borderColor",
                                       "shadows", "cursor") if k in e}
            print(json.dumps(keep))
