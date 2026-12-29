import json, os
OUT = os.path.join(os.environ["TEMP"], "vmetrics")

def T(tag):
    return json.load(open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8-sig"))

t = T("r0")
for e in t["elements"]:
    k = str(e.get("key") or "")
    if k in ("rune-frame", "title-bar", "workbench-frame", "stripe-left", "stripe-right", "stripe-handle-left",
             "islands-grid", "side-left", "toolwindow-project", "tw-project-header", "status-bar",
             "status-clock", "status-spacer", "tab-strip", "center-placeholder", "tree-row-0", "tree-row-1",
             "tree-row-2", "tree-label-2", "tree-icon-2", "tree-chevron-pad-3", "tree-label-3",
             "project-avatar", "project-menu-trigger", "main-menu-button", "gear-button", "title-bar-close",
             "title-bar-text", "status-root", "status-info"):
        r = e.get("rect")
        print(k, tuple(r) if r else None, "rad", e.get("radius"), "bl", e.get("baseline"), (e.get("textStyle") or {}).get("lineHeight"), (e.get("text") or e.get("label") or "")[:24])
print("--- status items")
for e in t["elements"]:
    k = str(e.get("key") or "")
    if k.startswith("status-"):
        print(k, tuple(e.get("rect") or ()), (e.get("text") or "")[:20])
print("--- tree rows full")
t2 = T("r2")
for e in t2["elements"]:
    k = str(e.get("key") or "")
    if k in ("log-col-hash-0", "log-msg-hash", "log-col-date-0") or k.startswith("log-file-0"):
        print(k, tuple(e.get("rect") or ()), (e.get("text") or e.get("label") or "")[:24])
print("--- r1 second tab")
t3 = T("r1")
for e in t3["elements"]:
    k = str(e.get("key") or "")
    if k in ("editor-tab-tab3", "editor-tab-label-tab3", "tab-split-right", "tab-actions-button", "editor-area", "editor-host"):
        print(k, tuple(e.get("rect") or ()), (e.get("text") or e.get("label") or "")[:24])
print("--- r3 diff keys")
t4 = T("r3")
ks = sorted(set(str(e.get("key") or "") for e in t4["elements"] if e.get("key")))
print([k for k in ks if k.startswith(("diff", "editor-host-tab"))][:30])
for e in t4["elements"]:
    k = str(e.get("key") or "")
    if k.endswith("-toolbar") or k.endswith("-labels") or k == "editor-host-tab-toolbar":
        print(k, tuple(e.get("rect") or ()))
print("--- r7 settings rows")
t5 = T("r7")
for e in t5["elements"]:
    k = str(e.get("key") or "")
    if k in ("settings-tree-general", "settings-search", "set-theme-select", "set-ok", "set-cancel", "set-apply") or k.startswith("settings-tree-"):
        print(k, tuple(e.get("rect") or ()), (e.get("text") or e.get("label") or "")[:24])
        if k.startswith("settings-tree-") and int(k.split("-")[-1]) > 4:
            break
