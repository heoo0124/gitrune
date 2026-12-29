import json, os
OUT = os.path.join(os.environ["TEMP"], "vmetrics")

def T(tag):
    return json.load(open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8-sig"))

def show(tag, prefs, n=200):
    t = T(tag)
    rows = []
    for e in t["elements"]:
        k = str(e.get("key") or "")
        if any(k == p or k.startswith(p) for p in prefs):
            rows.append((k, tuple(e.get("rect") or ()), e.get("radius"), (e.get("text") or e.get("label") or "")[:30], (e.get("textStyle") or {}).get("lineHeight"), (e.get("textStyle") or {}).get("size")))
    print("####", tag, "viewport", t.get("viewport"))
    for r in rows[:n]:
        print("  ", r)

show("r2", ["log-toolbar", "log-filters", "log-list", "log-row-", "log-col-", "log-graph-0", "log-graph-1", "log-refs-0", "log-subject-0", "log-details", "git-tabs", "git-tab-log", "log-branch-row-0", "log-branches"])
show("r9", ["stripe-", "islands-grid", "side-left", "toolwindow-project"])
show("r10", ["title-bar", "status-bar", "stripe-left", "stripe-button-project", "tw-project-header", "tab-strip"])
show("r11", ["pr-"])
show("r6nb", ["new-branch-card", "new-branch-name", "new-branch-dialog"])
show("r6cf", ["conflicts-card", "conflicts-title", "cf-header", "cf-list", "cf-footer"])
show("r6st", ["stash-dialog", "stash-message", "stash-card"])
show("r0b", ["commit-message", "commit-bar", "commit-row-0", "commit-label-1", "commit-toolbar-commit"])
show("r4s", ["stash-toolbar", "stash-row-0", "stash-row-1", "stash-time-0", "git-tabs"])
show("r5c", ["git-console", "git-console-bar", "git-console-line-0", "git-tab-console"])
show("r5w", ["wt-toolbar", "wt-row-0", "wt-tree", "wt-root"])
show("r8", ["notif-stack", "balloon-2"])
show("r7", ["settings-card", "settings-sidebar", "settings-body", "set-tw-names", "set-a11y-sec"])
show("r1", ["tab-strip", "editor-tab-tab", "editor-tab-close-tab2", "editor-tab-label-tab2"])
