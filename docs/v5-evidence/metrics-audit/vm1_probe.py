import json, os
OUT = os.path.join(os.environ["TEMP"], "vmetrics")

def keys(tag):
    t = json.load(open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8-sig"))
    return t

for tag, probe in [
    ("r0", ["title-bar", "tree-row-0", "status-bar", "stripe-left", "islands-grid"]),
    ("r0b", ["commit-row-0", "commit-message", "tw-commit-header", "commit-toolbar"]),
    ("r1", ["tab-strip", "editor-tab-"]),
    ("r3", ["diff-toolbar", "diff-labels", "diff-r"]),
    ("r7", ["settings-card", "settings-sidebar", "set-", "settings-body"]),
]:
    t = keys(tag)
    ks = sorted(set(str(e.get("key") or "") for e in t["elements"] if e.get("key")))
    hits = {p: [k for k in ks if k == p or k.startswith(p)][:4] for p in probe}
    print(tag, hits, "n=", len(ks))
