"""hf9 REAL-WINDOW wake A/B (the decisive product proof).

Why not the headless harness: the `--script/--tree/--at` stepper runs a frame (and therefore
AppSpec::poll) on EVERY stepped frame regardless of armed wakes, so it cannot exhibit
"nobody armed a wake for my pending job". Measured: a plain 60fps run of virtual length N lasts
~N/55 seconds of WALL time (frames cost ~0.03-0.2 ms in release), so an async query that needs
~0.6 s wall cannot land inside `--at 13/17/30` at all — and debug's ~10x slower frames buy the
same virtual wait ~10x more wall time, which is exactly why the SAME tree loads in debug.

This script instead runs a REAL window with NO script and NO synthetic input, and watches the
filesystem marker the Log page writes when (and only when) the finished page is ADOPTED by a
poll: `git-log-session.json` (app.rs log_persist, called from log_poll's Ok arm).

Timeline (release, deep-h8, 151 commits): tab opens at ~0.1 s, query completes ~1.5-2.5 s wall,
the tab-switch animation is over by ~0.5 s. So:
  * OLD (pre-hf9) exe: nothing is armed for a pending job → adoption waits for the next wake the
    shell does arm. `arm_notice_wake`'s only unconditional entry is the clock-MINUTE tick
    → adopt at ~58-60 s.
  * NEW (hf9) exe: 50 ms keyed self-poll while git_pending>0 → adopt at ~query completion.

Usage: python h9real.py <exe> <tag> <repo> <watch_s>
"""
import json
import os
import subprocess
import sys
import time

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"


def run(exe, tag, repo, watch_s, marker=None, steps=None, settle=0.0):
    rec = os.path.join(BASE, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    marker = marker or "git-log-session.json"
    mp = os.path.join(rec, marker)
    if os.path.exists(mp):
        os.remove(mp)
    env = dict(os.environ)
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    env["GITRUNE_RECENTS_DIR"] = rec
    # A real window: no --script, so nothing paces or forces frames.
    # --evidence-action dispatches the action through the app's own funnel at boot.
    argv = [exe, "--open", repo, "--size", "1200x800"]
    for sid in (steps or ["vcs.showLog"]):
        argv += ["--evidence-action", sid]
    t0 = time.time() + settle
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    adopt = None
    err = b""
    try:
        while time.time() - t0 < watch_s:
            if os.path.exists(mp):
                adopt = os.path.getmtime(mp) - t0
                break
            if p.poll() is not None:
                break
            time.sleep(0.1)
    finally:
        subprocess.call(["taskkill", "/F", "/PID", str(p.pid)], stderr=subprocess.DEVNULL)
        try:
            out, err = p.communicate(timeout=10)
        except Exception:
            out, err = b"", b""
    elpath = os.path.join(rec, "elements-at-death.json")
    txt = (err or b"").decode("utf-8", "replace")
    perf = [l for l in txt.splitlines() if "frames at" in l or "at-rest" in l]
    res = {"tag": tag, "exe": os.path.basename(exe), "repo": os.path.basename(repo),
           "adopt_s": (round(adopt, 2) if adopt else None), "watch_s": watch_s,
           "rc": p.returncode, "marker": marker, "perf_lines": perf,
           "stderr_tail": txt.strip().splitlines()[-4:]}
    print(json.dumps(res, ensure_ascii=False))
    with open(os.path.join(BASE, tag + ".real.json"), "w", encoding="utf-8") as fh:
        json.dump(res, fh, indent=1)
    return res


if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4]))
