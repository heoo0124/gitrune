import json, os
OUT = os.path.join(os.environ["TEMP"], "vmetrics")
t = json.load(open(os.path.join(OUT, "r3.tree.json"), encoding="utf-8-sig"))
ks = sorted(set(str(e.get("key") or "") for e in t["elements"] if e.get("key")))
print([k for k in ks if "diff" in k or "preview" in k][:40])
print([k for k in ks if k.startswith("editor-tab") or k == "tab-strip"][:12])
for e in t["elements"]:
    k = str(e.get("key") or "")
    if k in ("tab-strip", "diff-viewer", "preview-pane") or k.endswith("-toolbar"):
        print(k, e.get("rect"))
