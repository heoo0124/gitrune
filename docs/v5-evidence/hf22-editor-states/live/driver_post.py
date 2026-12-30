# hf22 unified post-arm rerun on the FINAL exe (F7BF9BC6…, mtime 04:50:57):
# a1/a2/a3 (Item1 pane flip) + b1/b2 (Item2 find quads), post side only — pre side stays
# (before.exe untouched; a-pre trees succeeded, b-pre trees from the fixed "Enter" script).
import json, os, sys

OUT = os.path.join(os.environ["TEMP"], "v5h22")
sys.path.insert(0, OUT)
import driver_base as B  # noqa: E402

DARK = "[appearance]\ntheme = \"dark\"\n"
OPENFILE = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}]
SEL = OPENFILE + [
    {"t": 4.0, "type": "tap", "x": 420.0, "y": 110.0, "wait_s": 0.6},
    {"t": 4.9, "type": "key", "name": "Home", "shift": True, "wait_s": 0.3},
    {"t": 5.3, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
    {"t": 5.7, "type": "key", "name": "ArrowDown", "shift": True, "wait_s": 0.3},
    {"t": 6.1, "type": "key", "name": "End", "shift": True, "wait_s": 0.6},
]
BLUR = SEL + [{"t": 6.9, "type": "tap", "key": "tree-row-0", "wait_s": 1.2}]
FIND = OPENFILE + [
    {"t": 4.0, "type": "key", "name": "f", "cmd": True, "wait_s": 1.0},
    {"t": 5.2, "type": "type", "text": "value", "wait_s": 1.2},
    {"t": 6.6, "type": "key", "name": "Enter", "wait_s": 1.4},
]

sp = B.script("a1-post", SEL)
B.run("post", "a1", sp, 7.4)
sp = B.script("a2-post", BLUR)
B.run("post", "a2", sp, 8.6)
sp = B.script("a3-post", BLUR)
B.run("post", "a3", sp, 8.6, settings=DARK)
sp = B.script("b1-post", FIND)
B.run("post", "b1", sp, 8.6)
sp = B.script("b2-post", FIND)
B.run("post", "b2", sp, 8.6, settings=DARK)

with open(os.path.join(OUT, "live-post.json"), "w", encoding="utf-8") as f:
    json.dump(B.DONE, f, indent=1)
print(json.dumps(B.DONE, indent=1))
