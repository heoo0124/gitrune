# Probe pass (MODE pr): pin the exact release-build lanes the final driver will assert.
# pA tree rows with/without stripe-project wake; pC typing lands + caret; pD Ctrl+F find
# bar; pE push-fail balloon body via --evidence-action. Own pids only.
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from j_lib import *  # noqa

seed_repo()
w("cart.rs", CART_RS + "pub const REL2_TOUCH: i32 = 1;  // probe dirty leg\n")
seed_rec()
src0 = APPLY_SRC + "def func_13(value):\n    total = value * 13 + 42\n"

print("### pA: --open, NO script (rows without any wake?)")
rc, tp = run("pA", None, 8, tree_ats=(6.5,))
v = view(tp)
print("  rc=%s tree_rows=%s labels=%s clock=%r" % (rc, len(K(v, "tree-row-")),
      sorted({v["lab"].get(k) for k in K(v, "tree-label-") if v["lab"].get(k)}),
      v["txt"].get("status-clock-text")))

print("### pB: --open + stripe-project wake")
rc, tp = run("pB", [TAP(2.0, "stripe-button-project", 2.5)], 10, tree_ats=(3.2, 7.6))
v0, v1 = mid(tp, 0), view(tp)
print("  rc=%s at3.2_rows=%s at7.6_rows=%s foc=%s" % (rc, len(K(v0, "tree-row-")),
      len(K(v1, "tree-row-")), v1["foc"][:3]))

print("### pC: dbl app.py -> tap editor -> End -> type ZZ (every=0.006)")
rc, tp = run("pC", [DBL(2.4, "tree-row-3", 3.0), TAP(6.4, "code-editor", 1.6),
                    KEY(8.6, "End", 1.8), TYP(11.2, "ZZ", 2.8, every=0.006)],
             20, tree_ats=(4.0, 9.6, 14.8))
for i in range(3):
    m = mid(tp, i)
    print("  dump%d rc=%s input_tail=%r caret=%r tab=%s dot=%s" % (
        i, rc, (m["txt"].get("input") or "")[-16:], m["lab"].get("status-caret"),
        [m["lab"].get(k) for k in K(m, "editor-tab-label-")][:2],
        K(m, "editor-tab-dot-") + K(m, "editor-tab-dotmark-")))
print("  disk_sha=%s (+%d B vs %d)" % (sha(open(os.path.join(REPO, "app.py"), "rb").read()),
      os.path.getsize(os.path.join(REPO, "app.py")) - len(src0), len(src0)))
w("app.py", src0)

print("### pD: Ctrl+F 'value' + Enter (every=0.006)")
rc, tp = run("pD", [DBL(2.4, "tree-row-3", 3.0), KEY(5.8, "f", 1.8, cmd=True),
                    TYP(8.4, "value", 2.6, every=0.006), KEY(13.4, "Enter", 2.4)],
             20, tree_ats=(9.6, 13.2, 17.0), snap=True)
v = view(tp)
fk = [k for k in v["ks"] if k.startswith("find-")]
print("  rc=%s find_keys=%s" % (rc, fk[:10]))
print("  find-input=%r count=%r foc=%s" % (v["txt"].get("find-input") or v["lab"].get("find-input"),
      v["lab"].get("find-count") or v["txt"].get("find-count"), v["foc"][:3]))
png = png = os.path.join(BASE, "%s.pD.png" % MODE)
print("  png=%s exists=%s" % (png, os.path.exists(png)))

print("### pE: push-fail balloon (--evidence-action vcs.push)")
rc, tp = run("pE", None, 24, tree_ats=(5.0, 11.5, 17.5), extra=["--evidence-action", "vcs.push"])
for i in range(3):
    m = mid(tp, i)
    bl = [(k, (m["txt"].get(k) or m["lab"].get(k) or ""))[:2] for k in m["ks"] if k.startswith("balloon")]
    print("  dump%d rc=%s balloons=%s notif_stack=%s" % (i, rc, bl[:6], "notif-stack" in m["ks"]))
    for k in [k for k in m["ks"] if k.startswith("balloon-")]:
        e = [x for x in m["els"] if str(x.get("key")) == k]
        if e:
            x = e[0]
            print("     %s r=%s fill=%s rad=%s ts=%s" % (k, x.get("rect"), x.get("fill"),
                  x.get("radius"), (x.get("textStyle") or {}).get("size")))
print("### pF: welcome recent-0 then wake")
rc, tp = run("pF", [TAP(2.0, "recent-0", 3.0), TAP(6.4, "stripe-button-project", 2.4)],
             16, tree_ats=(3.0, 5.2, 10.0), openrepo=False)
v0, v1 = mid(tp, 0), mid(tp, 1)
print("  rc=%s welcome_keys=%s rows@5.2=%s rows@10=%s clock=%r" % (rc, "recent-0" in v0["ks"],
      len(K(v1, "tree-row-")), len(K(mid(tp, 2), "tree-row-")),
      v1["txt"].get("status-clock-text")))
print("PROBE-DONE pids=%s" % len(PIDS))
