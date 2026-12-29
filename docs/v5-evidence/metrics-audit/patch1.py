import re
src = open("vm1.py", encoding="utf-8").read()
# r0: base = NO taps (project tree + chrome); r0b = commit window (rows + message field)
src = src.replace("""if want("r0"):
    rec = seed("r0")
    sp = script("r0", [{"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 1.8},
                       {"t": 3.6, "type": "tap", "key": "tw-commit-tool-expand", "wait_s": 1.6}])
    run("r0", rec, SHOP, sp, 6.5, snap=True)
    with open(os.path.join(OUT, "r0.tree.json"), encoding="utf-8-sig") as f:
        t0 = json.load(f)
    main_key = None
    for e in t0.get("elements", []):
        if str(e.get("key") or "").startswith("tree-label-") and (e.get("text") or e.get("label")) == "main.rs":
            main_key = e["key"]
            break
    with open(os.path.join(OUT, "discovery.json"), "w", encoding="utf-8") as f:
        json.dump({"main_key": main_key}, f)
    print("main.rs label key:", main_key, flush=True)
""", """if want("r0"):
    rec = seed("r0")
    sp = script("r0", [{"t": 1.6, "type": "tap", "key": "workbench-frame", "wait_s": 1.0}])
    run("r0", rec, SHOP, sp, 5.5, snap=True)

if want("r0b"):
    rec = seed("r0b")
    sp = script("r0b", [{"t": 1.6, "type": "tap", "key": "stripe-button-commit", "wait_s": 2.0},
                        {"t": 4.2, "type": "tap", "key": "tw-commit-tool-expand", "wait_s": 1.6}])
    run("r0b", rec, SHOP, sp, 7.0, snap=True)
""")
# r1: hardcode file labels (eoltarget.txt, README.md)
src = src.replace("""if want("r1"):
    d = json.load(open(os.path.join(OUT, "discovery.json"), encoding="utf-8"))
    mk = d.get("main_key") or "tree-label-2"
    rec = seed("r1")
    steps = [{"t": 2.0, "type": "double-click", "key": mk, "wait_s": 2.4},
             {"t": 5.2, "type": "double-click", "key": "tree-label-2", "wait_s": 2.4}]
    sp = script("r1", steps)
    run("r1", rec, SHOP, sp, 8.6, snap=True)
""", """if want("r1"):
    rec = seed("r1")
    steps = [{"t": 2.0, "type": "double-click", "key": "tree-label-3", "wait_s": 2.6},
             {"t": 5.4, "type": "double-click", "key": "tree-label-5", "wait_s": 2.6}]
    sp = script("r1", steps)
    run("r1", rec, SHOP, sp, 9.2, snap=True)
""")
# r3: double-click a FILE row (commit-label-1), not the group header
src = src.replace('"commit-label-0", "wait_s": 4.5', '"commit-label-1", "wait_s": 4.5')
# r6nb: no cancel tap
src = src.replace("""    sp = script("r6nb", [])
""", """    sp = script("r6nb", [])
""")
# r7: no Escape (dump while the card is open)
src = src.replace("""    sp = script("r7", [{"t": 2.4, "type": "wheel", "key": "settings-body", "dy": -220, "wait_s": 1.2},
                       {"t": 4.4, "type": "key", "name": "Escape", "wait_s": 0.8}])
    run("r7", rec, SHOP, sp, 6.5, extra=["--evidence-action", "file.settings"], snap=True)
""", """    sp = script("r7", [{"t": 2.4, "type": "wheel", "key": "settings-body", "dy": -220, "wait_s": 1.2}])
    run("r7", rec, SHOP, sp, 5.5, extra=["--evidence-action", "file.settings"], snap=True)
""")
open("vm1.py", "w", encoding="utf-8").write(src)
print("patched")
