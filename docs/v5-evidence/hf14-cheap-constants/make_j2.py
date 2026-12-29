import os, io

src = os.path.join(os.environ["TEMP"], "v5jr", "journey_rel.py")
dst = os.path.join(os.environ["TEMP"], "v5h14", "journey_j2.py")
text = io.open(src, encoding="utf-8").read()

# Preamble overrides: own base dir, exe via JR_EXE, own MODE.
text = text.replace('MODE = sys.argv[1] if len(sys.argv) > 1 else "practice"',
                    'MODE = "h14j2"')
text = text.replace('BASE = os.path.join(os.environ["TEMP"], "v5jr")',
                    'BASE = os.path.join(os.environ["TEMP"], "v5h14", "jr")')
text = text.replace('EXE = r"E:\\rust-target\\release\\gitrune-desktop.exe"',
                    'EXE = os.environ.get("JR_EXE") or r"E:\\rust-target\\debug\\gitrune-desktop.exe"')
text = text.replace("# Usage: python journey_rel.py practice|final",
                    "# Hotfix-14 quick: trimmed to J1+J2 (log rows load regression). Usage: python journey_j2.py")

# Truncate after the J2 block (everything from the J3 marker onward goes away).
marker = "# ---- J3 diff"
i = text.find(marker)
assert i > 0, "J3 marker not found"
tail = '''# ---- h14 quick stop: J1+J2 only (log rows still load after #4 pl / #9 band) ----
with open(os.path.join(BASE, "j2-results.json"), "w", encoding="utf-8") as f:
    json.dump({"rows": RESULTS, "pass": sum(1 for r in RESULTS if r["pass"]),
               "total": len(RESULTS), "exe": EXE}, f, indent=1)
print("J2QUICK SUMMARY %d/%d" % (sum(1 for r in RESULTS if r["pass"]), len(RESULTS)), flush=True)
for p in PIDS:
    subprocess.run(["taskkill", "/PID", str(p), "/T", "/F"], capture_output=True)
print("ALL DONE", flush=True)
'''
text = text[:i] + tail
io.open(dst, "w", encoding="utf-8").write(text)
print("written", dst, len(text))
