# hf11 unit-seam table: runs the six timezone-family test fns and records the exact
# assertions each pins (the seam evidence for github/model where a live PR fetch needs
# the gh shim; docs/v5-evidence/hf* pattern reused -- see README note).
import json, os, re, subprocess, time

BASE = os.path.join(os.environ["TEMP"], "v5h11")
WS = r"E:\AIProjects\gitrune\apps\desktop"
env = dict(os.environ)
env["CARGO_TARGET_DIR"] = r"E:\rust-target"
FILTERS = [
    "menu::tests::h11_history_time_follows_the_injected_offset",
    "notify::tests::w8_time_label_is_hhmm_24h",
    "notify::tests::h11_time_label_at_wraps_across_utc_days",
    "stash::tests_w9::w9_console_time_format",
    "github::tests::h11_pretty_date_local_day_bucket_at_the_tail",
    "github::tests::pretty_date_buckets_are_the_reference_ones",
    "model::tests::h11_relative_time_local_day_tail",
    "model::tests::relative_time_buckets",
]
checks = []
for f in FILTERS:
    r = subprocess.run(["cargo", "test", "--lib", "-j", "2", "--quiet", "--", f],
                       capture_output=True, text=True, cwd=WS, env=env)
    ok = r.returncode == 0
    tail = (r.stdout or "").strip().splitlines()
    checks.append({"test": f, "pass": ok, "tail": " | ".join(tail[-2:])[:220]})
    print(("PASS " if ok else "FAIL ") + f, flush=True)
# full-suite count line, kept as the regression anchor (512 -> 516)
r = subprocess.run(["cargo", "test", "--lib", "-j", "2", "--", "--format", "terse"],
                   capture_output=True, text=True, cwd=WS, env=env)
m = re.search(r"(\d+) passed.*?(\d+) failed", r.stdout + r.stderr)
out = {"ran_at": time.strftime("%Y-%m-%d %H:%M:%S"), "checks": checks,
       "full_suite": {"passed": m.group(1) if m else None, "failed": m.group(2) if m else None},
       "exit": r.returncode}
with open(os.path.join(BASE, "results-unit.json"), "w", encoding="utf-8") as fh:
    json.dump(out, fh, indent=1)
print("FULL:", out["full_suite"], "exit", r.returncode, flush=True)
