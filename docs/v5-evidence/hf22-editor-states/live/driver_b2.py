# hf22 b-series rerun (fixed): the OLD b1/b2 rc=2 was NOT the --at splice — the script step
# {"name":"Return"} is unknown to the kit's key table (rune tooling/script.rs:379 ->
# "unknown key Return" aborts the WHOLE validated script at 0.2s). DOM/script name is "Enter"
# (key_table.rs:104 dom_name "Enter"). a-arms survived because Home/End/ArrowDown are real names.
import json, os, sys

OUT = os.path.join(os.environ["TEMP"], "v5h22")
sys.path.insert(0, OUT)
import driver_base as B  # noqa: E402

DARK = "[appearance]\ntheme = \"dark\"\n"
OPENFILE = [{"t": 2.0, "type": "double-click", "key": "tree-row-2", "wait_s": 1.5}]
FIND = OPENFILE + [
    {"t": 4.0, "type": "key", "name": "f", "cmd": True, "wait_s": 1.0},
    {"t": 5.2, "type": "type", "text": "value", "wait_s": 1.2},
    {"t": 6.6, "type": "key", "name": "Enter", "wait_s": 1.4},
]
for side in ("pre", "post"):
    sp = B.script("b1-" + side, FIND)
    B.run(side, "b1", sp, 8.6)
    sp = B.script("b2-" + side, FIND)
    B.run(side, "b2", sp, 8.6, settings=DARK)
with open(os.path.join(OUT, "live-b.json"), "w", encoding="utf-8") as f:
    json.dump(B.DONE, f, indent=1)
print(json.dumps(B.DONE, indent=1))
