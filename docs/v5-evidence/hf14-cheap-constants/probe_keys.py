import json, os, sys

BASE = os.path.join(os.environ["TEMP"], "v5h14")
for name in sys.argv[1:]:
    tp = os.path.join(BASE, "rec-before", name + ".tree.json")
    if not os.path.exists(tp):
        print("MISSING", tp)
        continue
    d = json.load(open(tp, encoding="utf-8-sig"))
    els = d.get("elements") or []
    print("==", name, "els", len(els))
    for e in els:
        k = str(e.get("key") or "")
        if any(s in k for s in ("new-branch", "notif-stack", "balloon-", "unsaved", "settings-card",
                                "goto-dialog", "status-bar", "drop-stash", "read-only")):
            print("   ", k, e.get("rect"), "r=", e.get("radius"), e.get("textStyle") or "")
