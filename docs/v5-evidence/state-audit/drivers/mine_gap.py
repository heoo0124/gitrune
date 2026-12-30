# Mine docs/v5-gap-data g02..g21 for STATE-behavior rows (hover/selected/active/focus/disabled/drag).
import json, glob, os, re, io, sys

os.chdir(r"E:\AIProjects\gitrune\docs\v5-gap-data")
pat = re.compile(r"hover|:active|pressed|selected|focus|disabled|drag-over|drop|aria-current|aria-selected|aria-pressed|drag|scrim|overlay", re.I)
out = io.open(os.path.join(os.environ["TEMP"], "vstate", "gap-state-rows.txt"), "w", encoding="utf-8")
n = 0
for fp in sorted(glob.glob("g*.json")):
    if fp[:3] == "g01":
        continue
    d = json.load(io.open(fp, encoding="utf-8"))
    items = d.get("items") or []
    for i, r in enumerate(items):
        s = str(r)
        if pat.search(s):
            n += 1
            out.write("%s#%d | %s\n" % (fp[:-5], i, s[:400]))
out.write("TOTAL %d\n" % n)
out.close()
print("wrote rows:", n)
