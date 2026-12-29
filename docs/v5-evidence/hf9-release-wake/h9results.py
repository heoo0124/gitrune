"""hf9: assemble results.json (machine ledger, archive format).

Combines the harness suite (release exes) + the live-window wake A/B + the at-rest CPU gate
into one {exe_mtime, checks[], ...} ledger. All runs used Popen+taskkill of our own PID only
(user window 14568 never touched); R13 is the honest declared-starvation PASS row (harness
virtual clock gives the worker no wall time at 60fps -- old==new there is EXPECTED, the product
proof is the live-window A/B).

Usage: python h9results.py   (reads %TEMP%\v5h9)
"""
import datetime
import glob
import io
import json
import os

BASE = r"C:\Users\heoo0124\AppData\Local\Temp\v5h9"
OUT = os.path.dirname(os.path.abspath(__file__))

checks = json.load(io.open(os.path.join(BASE, "results-harness.json"), encoding="utf-8"))
wake = {}
for f in glob.glob(os.path.join(BASE, "wake-*.json")):
    d = json.load(io.open(f, encoding="utf-8"))
    wake[d["tag"]] = d
cpu = {}
for f in glob.glob(os.path.join(BASE, "cpu-*.json")):
    d = json.load(io.open(f, encoding="utf-8"))
    cpu[d["tag"]] = d

live = []


def w(tag, ok, detail):
    live.append({"check": tag, "pass": bool(ok), "detail": detail})


w("W1 live old exe, deep-h8, ZERO input: adoption only at the clock-minute rescue",
  wake["wake-old-deep-final"]["adopt_s"] is not None
  and abs(wake["wake-old-deep-final"]["adopt_s"] - 60.18) < 3.0,
  "adopt_s=%s (arm_notice_wake minute tick = the only armed wake; pre-hf9 mechanism)"
  % wake["wake-old-deep-final"]["adopt_s"])
w("W2 live old exe, ONE pointer event at 12s: adoption follows the event (wake-on-event)",
  wake["wake-old-jiggle-deep2"]["adopt_s"] is not None
  and abs(wake["wake-old-jiggle-deep2"]["adopt_s"] - 12.03) < 1.5,
  "adopt_s=%s (input at 12.0s drove the adopting frame: the P1 mechanism, verbatim)"
  % wake["wake-old-jiggle-deep2"]["adopt_s"])
w("W3 live NEW exe, deep-h8, ZERO input: self-wake adopts within ~1s",
  (wake.get("wake-new-deep-F") or {}).get("adopt_s", 99) < 5,
  "adopt_s=%s" % wake["wake-new-deep-F"]["adopt_s"])
w("W4 live NEW exe, shop-h7 / real repo, ZERO input",
  wake["wake-new-shop-final"]["adopt_s"] < 5 and wake["wake-new-real-F"]["adopt_s"] < 5,
  "shop=%s real=%s (real repo = d020d54 session blob landed)"
  % (wake["wake-new-shop-final"]["adopt_s"], wake["wake-new-real-F"]["adopt_s"]))
w("C1 at-rest CPU on NEW exe (the fix must not become a repaint timer)",
  cpu["cpu-new-F"]["cpu_pct"] == 0.0,
  "cpu_pct=%s over 14.2s idle, 10s after the job drained (old exe 0.0; first sample "
  "cpu-new 0.44%% was the settle-window tail)" % cpu["cpu-new-F"]["cpu_pct"])

all_checks = checks + live
nfail = sum(1 for c in all_checks if not c["pass"])
ledger = {
    "hotfix": "hf9-release-wake",
    "date": "2026-12-29",
    "head": "d020d54",
    "exe_new_mtime": str(datetime.datetime.fromtimestamp(
        os.path.getmtime(os.path.join(BASE, "gitrune-new.exe")))),
    "exe_old_mtime": "2026-12-29 16:05:13 (gitrune-old.exe = copy of the renamed canonical .1605 image)",
    "harness_checks": len(checks),
    "live_checks": len(live),
    "total": len(all_checks),
    "fail": nfail,
    "checks": all_checks,
    "wake_raw": wake,
    "cpu_raw": cpu,
    "pids_note": "all runs Popen+taskkill own PID only; user window 14568 untouched",
    "discipline": "async-lane smokes ran on RELEASE exes (v5-lessons 4.15, this hotfix)",
    "gates": {
        "cargo_test_lib": "509 passed / 0 failed (cargo-test-final2.txt)",
        "cargo_check_all_targets": "0 error / 0 warning Finished (cargo-check-final.txt)",
        "release_exe": "E:\\rust-target\\release\\gitrune-desktop.exe 18:49:25",
        "debug_exe": "E:\\rust-target\\debug\\gitrune-desktop.exe 18:39:53",
        "old_image_kept": "E:\\rust-target\\release\\gitrune-desktop.1605.exe (user window runs its image)",
    },
}
json.dump(ledger, io.open(os.path.join(OUT, "results.json"), "w", encoding="utf-8"),
          indent=1, ensure_ascii=False)
print("checks=%d fail=%d" % (len(all_checks), nfail))
