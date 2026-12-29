"""hf9 REAL-WINDOW wake forensics (the decisive product proof; the harness cannot show this).

Why not the headless harness: `--script/--tree/--at` steps a VIRTUAL clock and runs
AppSpec::poll on EVERY stepped frame regardless of armed wakes, so the harness can never exhibit
"nobody armed a wake for my pending job". (Its own 0-row reads at `--at 13/17/30` are a different
artifact: release frames cost ~0.03 ms of wall time, so 30 virtual seconds buy the git worker
~0.5 s wall and the query simply has not finished yet — see h9fps.py.)

Here a REAL window opens a repo and switches to the Log tab through the app's own action funnel
(`--evidence-action vcs.showLog`), then NOTHING happens: no script, no pointer, no key. The
adoption marker is on disk: `git-log-session.json` is written by `log_persist`, reached only from
`log_poll`'s success arm, i.e. only when a poll actually adopts the finished page.

Variants:
  none      : no input at all after the tab switch  (pure self-wake)
  jiggle@T  : exactly ONE pointer move at T seconds (wake-on-event proof)

Expected (measured):
  old exe, none     -> adoption at ~60 s  = arm_notice_wake's clock-MINUTE fallback rescues it
  old exe, jiggle@10-> adoption at ~10 s  = wake-on-event only (the P1 mechanism)
  new exe, none     -> adoption at ~4 s   = the 50 ms pending-job wake adopts it, no input

Usage: python h9wake.py <exe> <tag> <repo> <watch_s> [jiggle_at_s]
"""
import ctypes
import json
import os
import subprocess
import sys
import time
from ctypes import wintypes

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"
user32 = ctypes.windll.user32
user32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
user32.GetCursorPos.argtypes = [ctypes.POINTER(wintypes.POINT)]
user32.IsWindowVisible.restype = wintypes.BOOL
user32.GetWindowThreadProcessId.restype = wintypes.DWORD

EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def find_window(pid):
    """First visible top-level window owned by `pid`."""
    out = []

    def cb(hwnd, _lparam):
        wpid = wintypes.DWORD(0)
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(wpid))
        if wpid.value == pid and user32.IsWindowVisible(hwnd):
            out.append(hwnd)
        return True

    user32.EnumWindows(EnumWindowsProc(cb), 0)
    return out[0] if out else None


class RECT(ctypes.Structure):
    _fields_ = [("l", ctypes.c_long), ("t", ctypes.c_long), ("r", ctypes.c_long), ("b", ctypes.c_long)]


def jiggle(pid):
    """Real pointer input that our window CANNOT ignore: PostMessage WM_MOUSEMOVE (z-order
    independent — the harness/IDE windows can sit above ours) plus a SetCursorPos pass over a
    point WindowFromPoint attributes to our pid. Either one forces a frame, and a frame runs
    poll_all — which is exactly the wake the shell never armed for its own jobs."""
    hwnd = find_window(pid)
    if not hwnd:
        return False
    rc = RECT()
    user32.GetWindowRect(ctypes.c_void_p(hwnd), ctypes.byref(rc))
    ours = set()
    for fx in (0.25, 0.5, 0.75):
        for fy in (0.3, 0.55, 0.8):
            px = int(rc.l + (rc.r - rc.l) * fx)
            py = int(rc.t + (rc.b - rc.t) * fy)
            w = user32.WindowFromPoint(wintypes.POINT(px, py))
            wpid = wintypes.DWORD(0)
            if w:
                user32.GetWindowThreadProcessId(w, ctypes.byref(wpid))
            if wpid.value == pid:
                ours.add((px, py, w))
    ok = False
    for px, py, w in sorted(ours):
        user32.SetCursorPos(px, py)
        time.sleep(0.06)
        user32.SetCursorPos(px + 6, py + 4)
        time.sleep(0.06)
        ok = True
    # Direct posted moves as well (works even if no point of ours is topmost).
    WM_MOUSEMOVE = 0x0200
    for (lx, ly) in ((300, 300), (320, 340), (360, 300)):
        user32.PostMessageW(wintypes.HWND(hwnd), WM_MOUSEMOVE, 0, (ly << 16) | (lx & 0xFFFF))
        time.sleep(0.05)
    return ok or bool(ours)


def run(exe, tag, repo, watch_s, jiggle_at=None, marker="git-log-session.json"):
    rec = os.path.join(BASE, "rec-" + tag)
    os.makedirs(rec, exist_ok=True)
    mp = os.path.join(rec, marker)
    if os.path.exists(mp):
        os.remove(mp)
    env = dict(os.environ)
    env["GITRUNE_VERSION"] = "0.5.0-alpha1"
    env["GITRUNE_RECENTS_DIR"] = rec
    argv = [exe, "--open", repo, "--size", "1200x800", "--evidence-action", "vcs.showLog"]
    t0 = time.time()
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    adopt = None
    did_jiggle = False
    try:
        while time.time() - t0 < watch_s:
            now = time.time() - t0
            if os.path.exists(mp):
                adopt = os.path.getmtime(mp) - t0
                break
            if jiggle_at is not None and not did_jiggle and now >= jiggle_at:
                did_jiggle = jiggle(p.pid)
                print("jiggle at %.1fs -> %s" % (now, did_jiggle))
            if p.poll() is not None:
                break
            time.sleep(0.05)
    finally:
        subprocess.call(["taskkill", "/F", "/PID", str(p.pid)], stderr=subprocess.DEVNULL)
        try:
            p.communicate(timeout=10)
        except Exception:
            pass
    res = {"tag": tag, "exe": os.path.basename(exe), "repo": os.path.basename(repo),
           "adopt_s": (round(adopt, 2) if adopt is not None else None),
           "jiggle_at": jiggle_at, "jiggled": did_jiggle, "watch_s": watch_s, "rc": p.returncode}
    print(json.dumps(res))
    with open(os.path.join(BASE, tag + ".wake.json"), "w", encoding="utf-8") as fh:
        json.dump(res, fh, indent=1)
    return res


if __name__ == "__main__":
    j = float(sys.argv[5]) if len(sys.argv) > 5 else None
    run(sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4]), j)
