"""hf9: at-rest discipline + live wake checks for results.json.

W4 asserts the fix is a *pending-job* timer, not a repaint loop: with no jobs in flight, a live
window must stay at ~0 % CPU (rune draws no frames at rest) on BOTH exes, and while a job runs
the new exe must be the one that adopts (W1). CPU is sampled from the process times via
GetProcessTimes through tasklist-free psutil-free means: we use ctypes GetProcessTimes on the
child handle.
"""
import ctypes
import json
import os
import subprocess
import time
from ctypes import wintypes

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"
kernel32 = ctypes.windll.kernel32


class FILETIME(ctypes.Structure):
    _fields_ = [("lo", wintypes.DWORD), ("hi", wintypes.DWORD)]


def cpu_seconds(handle):
    ct = FILETIME()
    et = FILETIME()
    kt = FILETIME()
    ut = FILETIME()
    if not kernel32.GetProcessTimes(handle, ctypes.byref(ct), ctypes.byref(et), ctypes.byref(kt), ctypes.byref(ut)):
        return None
    def val(f):
        return (f.hi << 32 | f.lo) / 1e7
    return val(kt) + val(ut)


def sample(exe, tag, repo, settle_s=6.0, watch_s=14.0):
    """Open a live window on `repo` (Log tab), wait for the job to settle, then measure CPU
    over `watch_s` of doing nothing at all."""
    rec = os.path.join(BASE, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    env = dict(os.environ)
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    env["GITRUNE_RECENTS_DIR"] = rec
    p = subprocess.Popen([exe, "--open", repo, "--size", "1200x800", "--evidence-action", "vcs.showLog"],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    time.sleep(settle_s)
    t0 = time.time()
    c0 = cpu_seconds(p._handle)
    time.sleep(watch_s)
    c1 = cpu_seconds(p._handle)
    subprocess.call(["taskkill", "/F", "/PID", str(p.pid)], stderr=subprocess.DEVNULL)
    p.communicate(timeout=10)
    wall = time.time() - t0
    busy = None if c0 is None or c1 is None else (c1 - c0)
    res = {"tag": tag, "exe": os.path.basename(exe), "wall_s": round(wall, 2),
           "cpu_s": (round(busy, 3) if busy is not None else None),
           "cpu_pct": (round(100.0 * busy / wall, 2) if busy is not None else None)}
    print(json.dumps(res))
    json.dump(res, open(os.path.join(BASE, tag + ".cpu.json"), "w"), indent=1)
    return res


if __name__ == "__main__":
    import sys
    settle = float(sys.argv[4]) if len(sys.argv) > 4 else 6.0
    sample(sys.argv[1], sys.argv[2], sys.argv[3], settle_s=settle)
