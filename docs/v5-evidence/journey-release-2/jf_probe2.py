# Probe pass 2 (MODE pb): pG seeded settings.toml [appearance] theme=dark actually flips;
# pH full commit flow -> success balloon adopt + field text via key-'input' scan.
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from j_lib import *  # noqa


def input_texts(v):
    return [str(e.get("text") or "") for e in v["els"] if str(e.get("key")) == "input"]


seed_repo()
w("cart.rs", CART_RS + "pub const REL2_TOUCH: i32 = 1;  // probe dirty leg\n")
seed_rec()

print("### pG dark via seeded settings.toml")
setp = os.path.join(REC, "settings.toml")
open(setp, "w", newline="\n", encoding="utf-8").write(
    "[general]\nreopenLastProject = false\n[appearance]\ntheme = \"dark\"\n")
rc, tp = run("pG", [DBL(2.4, "tree-row-3", 3.0)], 10, tree_ats=(8.0,), snap=True)
v = view(tp)
print("  rc=%s dark=%s root_fill=%s png=%s" % (rc, v["dark"], v["fill"].get("workbench-root"),
      os.path.exists(os.path.join(BASE, "pb.pG.png"))))
try:
    print("  wb=%s editor=%s" % (v["fill"].get("workbench-root"), v["fill"].get("code-editor")))
except Exception:
    pass

print("### pH commit flow: typing into commit-message + adopt balloon")
open(setp, "w", newline="\n", encoding="utf-8").write("[general]\nreopenLastProject = false\n")
rc, tp = run("pH", [KEY(2.6, "k", 3.2, cmd=True), TAP(7.0, "commit-check-1", 1.6),
                    TAP(9.0, "commit-message", 1.4), KEY(10.8, "a", 1.2, cmd=True),
                    KEY(12.4, "Delete", 1.4), TYP(14.2, SUBJ1, 3.4, every=0.006),
                    TAP(18.6, "commit-button", 9.0)],
             34, tree_ats=(16.5, 23.0, 27.0, 31.0), extra=["--fps", "960", "--notice-fade-ms", "90000"])
print("  rc=%s" % rc)
m = mid(tp, 0)
its = input_texts(m)
print("  dump16.5 inputs=%r foc=%s" % ([t[-70:] for t in its], m["foc"][:3]))
for i in range(1, 4):
    mm = mid(tp, i)
    bl = [(k, (mm["txt"].get(k) or mm["lab"].get(k) or "")) for k in mm["ks"] if k.startswith("balloon")]
    print("  dump%d balloons=%s" % (i, bl[:4]))
print("  HEAD subject via git: %r" % g("log", "-1", "--format=%s").strip())
names = g("show", "--name-only", "--format=", "HEAD").strip()
print("  files: %r porcelain=%r" % (names, g("status", "--porcelain").strip().replace("\n", " | ")))
print("PROBE2-DONE pids=%s" % len(PIDS))
