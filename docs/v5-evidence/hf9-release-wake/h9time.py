"""hf9: when does the release Log page actually get adopted, in VIRTUAL vs WALL time?

One run, many tree checkpoints (--tree-at), so we can see the first checkpoint with log-row-*
keys. rune's headless loop steps a VIRTUAL clock (dt=1/fps per iteration) unless --realtime,
so a virtual second only buys the worker thread as much WALL time as one frame costs.

Usage: python h9time.py <exe> <tag> <repo> <at> [realtime]
"""
import io
import json
import os
import subprocess
import time

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"


def run(exe, tag, repo, at, realtime=False, checkpoints=None, fps=None):
    rec = os.path.join(BASE, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    sp = os.path.join(BASE, tag + ".script.json")
    tp = os.path.join(BASE, tag + ".tree.json")
    steps = [
        {"t": 3.0, "type": "tap", "key": "stripe-button-git", "wait_s": 2.5},
        {"t": 5.8, "type": "tap", "key": "git-tab-log", "wait_s": 3.0},
    ]
    json.dump(steps, io.open(sp, "w", encoding="utf-8"))
    cps = checkpoints or [6, 8, 10, 12, 16, 20, 26, 34, 44]
    argv = [exe, "--open", repo, "--size", "1440x900", "--script", sp, "--tree", tp,
            "--tree-at", ",".join(str(c) for c in cps), "--at", str(at)]
    if fps:
        argv += ["--fps", str(fps)]
    if realtime:
        argv.append("--realtime")
    env = dict(os.environ)
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    env["GITRUNE_RECENTS_DIR"] = rec
    t0 = time.time()
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    out, err = p.communicate(timeout=at * 12 + 300)
    wall = time.time() - t0
    subprocess.call(["taskkill", "/F", "/PID", str(p.pid)], stderr=subprocess.DEVNULL)
    io.open(os.path.join(BASE, tag + ".stderr.txt"), "wb").write(err or b"")
    marks = []
    for i, c in enumerate(cps):
        tpn = os.path.join(BASE, "%s.tree.%d.json" % (tag, i))
        if not os.path.exists(tpn):
            continue
        els = json.load(io.open(tpn, encoding="utf-8-sig"))["elements"]
        ks = [str(x.get("key")) for x in els if x.get("key")]
        rows = len([k for k in ks if k.startswith("log-row-")])
        loading = any(k.startswith("log-loading") for k in ks)
        marks.append({"at": c, "rows": rows, "loading": loading, "els": len(els)})
    stderr = (err or b"").decode("utf-8", "replace")
    frameline = [ln for ln in stderr.splitlines() if "frames at" in ln or "at-rest" in ln]
    res = {"tag": tag, "wall_s": round(wall, 2), "rc": p.returncode, "realtime": realtime,
           "marks": marks, "stderr_perf": frameline}
    print(json.dumps(res, ensure_ascii=False))
    return res


if __name__ == "__main__":
    import sys
    run(sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), len(sys.argv) > 5 and sys.argv[5] == "rt")
