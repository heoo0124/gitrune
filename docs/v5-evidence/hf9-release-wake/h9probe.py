"""hf9 release-wake probe runner (OLD exe control).

Runs one exe through the canonical chain (open -> stripe-button-git -> git-tab-log) and dumps
the a11y tree at several checkpoints (--tree-at) plus stderr, so we can see (a) whether the Log
page job ever lands, (b) whether anything is adopted later without a new input event.

Usage: python h9probe.py <exe> <tag> <repo> <at> [mode]
  mode: plain | late (extra tap at t=at-6) | rt (--realtime)
"""
import io
import json
import os
import subprocess
import sys

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"


def steps(mode, at):
    s = [
        {"t": 3.0, "type": "tap", "key": "stripe-button-git", "wait_s": 2.5},
        {"t": 5.8, "type": "tap", "key": "git-tab-log", "wait_s": 3.0},
    ]
    if mode == "late":
        # A late input event AFTER the job should have completed: if rows only adopt now,
        # the shell is wake-on-event only.
        s.append({"t": max(8.0, at - 6.0), "type": "move", "x": 700.0, "y": 700.0, "wait_s": 3.0})
    return s


def probe(exe, tag, repo, at, mode="plain"):
    os.makedirs(BASE, exist_ok=True)
    rec = os.path.join(BASE, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    sp = os.path.join(BASE, tag + ".script.json")
    tp = os.path.join(BASE, tag + ".tree.json")
    json.dump(steps(mode, at), io.open(sp, "w", encoding="utf-8"))
    env = dict(os.environ)
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    env["GITRUNE_RECENTS_DIR"] = rec
    argv = [exe, "--open", repo, "--size", "1440x900", "--script", sp, "--tree", tp, "--at", str(at)]
    if mode == "rt":
        argv.append("--realtime")
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    try:
        out, err = p.communicate(timeout=at * 6 + 240)
    except subprocess.TimeoutExpired:
        subprocess.call(["taskkill", "/F", "/PID", str(p.pid)], stderr=subprocess.DEVNULL)
        out, err = b"", b"TIMEOUT"
        p = None
    io.open(os.path.join(BASE, tag + ".stderr.txt"), "wb").write(err or b"")
    io.open(os.path.join(BASE, tag + ".stdout.txt"), "wb").write(out or b"")
    els = json.load(io.open(tp, encoding="utf-8-sig"))["elements"] if os.path.exists(tp) else []
    ks = [str(x.get("key")) for x in els if x.get("key")]
    rows = [k for k in ks if k.startswith("log-row-")]
    graph = [k for k in ks if k.startswith("log-graph-")]
    loading = [x for x in els if str(x.get("key", "")).startswith("log-loading")]
    errtxt = (err or b"").decode("utf-8", "replace")
    hits = [ln.strip()[:120] for ln in errtxt.splitlines() if ("panic" in ln.lower() or "gitrune:" in ln)]
    res = {"tag": tag, "exe": os.path.basename(exe), "at": at, "mode": mode,
           "rc": (p.returncode if p else -1), "els": len(els), "rows": len(rows),
           "graph": len(graph), "loading": bool(loading),
           "stderr_hits": hits[:12], "stderr_len": len(errtxt)}
    print(json.dumps(res, ensure_ascii=False))
    return res


if __name__ == "__main__":
    exe, tag, repo, at = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    mode = sys.argv[5] if len(sys.argv) > 5 else "plain"
    probe(exe, tag, repo, at, mode)
