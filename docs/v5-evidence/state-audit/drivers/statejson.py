import json, io, os

OUT = os.path.join(os.environ["TEMP"], "vstate")
POST = os.path.join(os.environ["TEMP"], "vstate-post")
STATE = r"E:\AIProjects\gitrune\docs\v5-evidence\state-audit\state.json"

def rows_from(d, tag):
    out = []
    for e in d["elements"]:
        k = e.get("key")
        if not k:
            continue
        rec = {"tag": tag, "key": k, "path": e["path"], "role": e.get("role"),
               "label": (e.get("label") or "")[:60], "fill": e.get("fill"),
               "border": e.get("borderColor"), "color": e.get("color"),
               "hover": e.get("hover"), "press": e.get("press"),
               "opacity": e.get("opacity"), "disabled": e.get("disabled"),
               "focused": e.get("focused"), "focusVisible": e.get("focusVisible")}
        out.append(rec)
    return out


all_rows = []
meta = {}
for base in (OUT, POST):
    for f in sorted(os.listdir(base)):
        if not f.endswith(".tree.json"):
            continue
        tag = f[:-10]
        d = json.load(io.open(os.path.join(base, f), encoding="utf-8"))
        all_rows += rows_from(d, tag)
        meta[tag] = {"title": d.get("title"), "pointer": d.get("pointer"),
                     "n_elements": len(d["elements"]), "src": os.path.basename(base)}

json.dump({"generated": "2026-12-30", "exe_pre": "2026-12-30 06:41:39 (HEAD 06ade2d)",
           "exe_post": "2026-12-30 08:45:48 (GITRUNE_VERSION=06ade2d+state-audit)",
           "scenarios": sorted(meta), "meta": meta, "rows": all_rows},
          io.open(STATE, "w", encoding="utf-8"), indent=1)
print("wrote", STATE, "rows", len(all_rows), "scenarios", len(meta))
