# Copy the archived state-audit capture drivers into %TEMP%\v5h17a\stateaudit with the dump
# dir retargeted (archived drivers under docs/ are NEVER edited). EXE stays the canonical debug
# path = post-fix build (mtime 13:51:36). Own-PID kill discipline inherited from the drivers.
import io, os, re

SRC = r"E:\AIProjects\gitrune\docs\v5-evidence\state-audit\drivers"
DST = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit")
OUTDIR = os.path.join(DST, "out")
os.makedirs(OUTDIR, exist_ok=True)

for name in ("probe.py", "vs1.py", "vs2.py", "vs3.py", "vs4.py", "post.py"):
    s = io.open(os.path.join(SRC, name), encoding="utf-8").read()
    s2 = s.replace('os.environ["TEMP"], "vstate-post"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "outpost"')
    s2 = s2.replace('os.environ["TEMP"], "vstate"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "out"')
    s2 = s2.replace('os.path.join(OUT, "drop-me.txt")', 'os.path.join(OUT, "drop-me.txt")')
    assert s2 != s, "no retarget hit in " + name
    with io.open(os.path.join(DST, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(s2)
    print("retargeted", name)
print("DONE")
