# Primary-button REST vs HOVER: open new-branch dialog twice; dump A never hovers the button,
# dump B parks the pointer on it. Compare the button-centre pixels.
import json, os, shutil, subprocess, time
from PIL import Image

EXE = r"E:\rust-target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5h17b", "stateaudit", "out")
SHOP = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
PIDS = []


def rec(tag):
    p = os.path.join(OUT, "rec-" + tag)
    shutil.rmtree(p, ignore_errors=True)
    os.makedirs(p)
    return p


def run(tag, steps, at):
    tp = os.path.join(OUT, tag + ".tree.json")
    sp = os.path.join(OUT, tag + ".script.json")
    with open(sp, "w", encoding="utf-8") as f:
        json.dump(steps, f, indent=1)
    argv = [EXE, "--size", "1440x900", "--at", str(at), "--fps", "240", "--tree", tp,
            "--script", sp, "--snap", os.path.join(OUT, tag + ".png"), "--open", SHOP,
            "--evidence-action", "vcs.newBranch"]
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = rec(tag)
    with open(os.path.join(OUT, tag + ".err.txt"), "w") as err:
        p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=err, env=env)
        PIDS.append(p.pid)
        try:
            p.wait(timeout=120)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)


run("x1rest", [{"t": 2.0, "type": "move", "at": [40.0, 700.0]}], 3.2)
run("x2hover", [{"t": 2.0, "type": "move", "key": "new-branch-create", "wait_s": 0.8}], 3.2)

for tag in ("x1rest", "x2hover"):
    d = json.load(open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8"))
    im = Image.open(os.path.join(OUT, tag + ".png")).convert("RGB")
    e = next((x for x in d["elements"] if x.get("key") == "new-branch-create"), None)
    if not e:
        print(tag, "NO BUTTON"); continue
    r = e["rect"]
    sx = im.width / 1440.0
    c = "#%02x%02x%02x" % im.load()[int((r[0] + r[2] / 2) * sx), int((r[1] + r[3] / 2) * sx)]
    print(tag, "fill", e.get("fill"), "hover", e.get("hover"), "px", c, "rect", [round(v) for v in r])
