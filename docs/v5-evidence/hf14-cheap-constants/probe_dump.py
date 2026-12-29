import json, os, sys

tp = sys.argv[1]
d = json.load(open(tp, encoding="utf-8-sig"))
print("top keys:", list(d.keys()))
els = d.get("elements") or []
print("roots:", len(els))


def walk(nodes, out):
    for x in nodes:
        out.append(x)
        walk(x.get("children") or [], out)


all_els = []
walk(els, all_els)
print("total els:", len(all_els))
keys = {}
for e in all_els:
    k = str(e.get("key") or "")
    if k and k not in keys:
        keys[k] = e
for probe in ["git-tabs", "git-tab-log", "log-row-0", "log-row-1", "log-graph-0",
              "log-subject-0", "log-col-author-0", "log-col-date-0",
              "stripe-label-project", "stripe-button-project", "notif-stack",
              "new-branch-card", "new-branch-name"]:
    e = keys.get(probe)
    print(probe, "=>", e.get("bounds") if e else None)
