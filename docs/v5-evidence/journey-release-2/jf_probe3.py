# Probe 3 (MODE pc): pI blurred-pane selection stand-in #c9e3ff pixel lane (tap stripe-git
# to steal editor focus); pJ merged console+push: --evidence-action vcs.push + console tab
# -> console Cmd line + balloon still mounted + timeline local.
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from j_lib import *  # noqa
from PIL import Image
import collections

input_texts = lambda v: [str(e.get("text") or "") for e in v["els"] if str(e.get("key")) == "input"]

seed_repo()
w("cart.rs", CART_RS + "pub const REL2_TOUCH: i32 = 1;  // probe dirty leg\n")
seed_rec()

rc, tp = run("pI", [DBL(2.4, "tree-row-3", 3.0), MV(6.4, "code-editor", 1.2), TX(8.0, 420, 110, 1.2),
                    KEY(9.4, "Home", 0.5, shift=True), KEY(10.1, "ArrowDown", 0.5, shift=True),
                    KEY(10.8, "ArrowDown", 0.5, shift=True), KEY(11.5, "End", 0.5, shift=True),
                    TAP(12.6, "stripe-button-commit", 2.4)],
             20, tree_ats=(12.4, 16.2), snap=True)
v = view(tp)
its = input_texts(v)
print("pI rc=%s foc=%s inputs=%s tab=%s" % (rc, v["foc"][:3], [t[:24] for t in its],
      [v["lab"].get(k) for k in K(v, "editor-tab-label-")][:2]))
im = Image.open(os.path.join(BASE, "pc.pI.png")).convert("RGB")
c = collections.Counter(im.getdata())
for name, rgb in {"c9e3ff": (201, 227, 255), "a6d2ff": (166, 210, 255), "f7f8f9": (247, 248, 249)}.items():
    print("  pI", name, "exact", c.get(rgb, 0), "near",
          sum(vv for k, vv in c.items() if sum(abs(a - b) for a, b in zip(k, rgb)) <= 24))

rc, tp = run("pJ", [TAP(3.0, "stripe-button-git", 2.2), TAP(6.4, "git-tab-console", 3.0)],
             18, tree_ats=(8.0, 12.0, 15.5), extra=["--evidence-action", "vcs.push"])
for i in range(3):
    m = mid(tp, i)
    lines = [(k, m["lab"].get(k, "")) for k in m["ks"] if k.startswith("git-console-line-")]
    times = [(k, m["txt"].get(k)) for k in m["ks"] if k.startswith("git-console-time-")]
    bl = [(k, (m["txt"].get(k) or m["lab"].get(k) or "")) for k in m["ks"] if k.startswith("balloon-")]
    print("pJ dump%d rc=%s lines=%s times=%s balloons=%s" % (
        i, rc, lines[:6], times[:3], [b[1][:30] for b in bl[:4]]))
print("PROBE3-DONE pids=%s" % len(PIDS))
