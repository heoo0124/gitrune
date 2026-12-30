import json, io, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "vstate")


def load(tag):
    d = json.load(io.open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8"))
    im = Image.open(os.path.join(OUT, tag + ".png")).convert("RGB")
    return d, im


def px(im, x, y):
    sx = im.width / 1440.0
    return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]


def key(d, k):
    return next((e for e in d["elements"] if e.get("key") == k), None)


# Primary button REST vs HOVER (u4 = typed + hovered; dialog default OK lanes elsewhere:
# conflicts card buttons from s9; pull dialog from s6/u4d).
for tag in ("u4d", "u4", "s9", "s6"):
    p = os.path.join(OUT, tag + ".tree.json")
    if not os.path.exists(p):
        continue
    d, im = load(tag)
    for e in d["elements"]:
        k = e.get("key", "") or ""
        if any(x in k for x in ("-ok", "create", "resolve", "merge-", "stash-")) and e.get("role") in (
            "button",
        ):
            r = e["rect"]
            print(tag, k, "fill", e.get("fill"), "hover", e.get("hover"), "disabled",
                  e.get("disabled"), "rect", [round(v) for v in r],
                  "px-center", px(im, r[0] + r[2] / 2, r[1] + r[3] / 2))

# Balloon (s2 of metrics lane had one): hover-pause is behavioural (unit test); check the
# balloon card border/fill from an existing dump if any balloon element exists here.
for tag in ("s9",):
    d, im = load(tag)
    for e in d["elements"]:
        k = e.get("key", "") or ""
        if "conflict" in k or "cr-" in k:
            print(tag, k, e.get("fill"), e.get("borderColor"), e.get("disabled"))
