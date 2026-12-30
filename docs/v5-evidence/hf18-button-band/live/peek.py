import json, os, sys
OUT = os.path.join(os.environ["TEMP"], "v5h18", "live")

def keys(tag):
    d = json.load(open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8-sig"))
    ks = {}
    stack = list(d.get("elements") or [])
    while stack:
        x = stack.pop()
        k = x.get("key")
        if k and k not in ks:
            ks[k] = tuple(x["rect"])
        stack.extend(x.get("children") or [])
    return ks

for tag in sys.argv[1:]:
    ks = keys(tag)
    print("==", tag, "total", len(ks))
    print("  find:", {k: v for k, v in ks.items() if "find" in k})
    print("  editor tabs:", [k for k in ks if k.startswith("editor-tab")])
    print("  commit-label-1:", ks.get("commit-label-1"))
    print("  about:", {k: v for k, v in ks.items() if "about" in k})
    print("  settings-ok:", ks.get("settings-ok"))
