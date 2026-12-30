import json, io, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "vstate")


def load(tag):
    d = json.load(io.open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8"))
    im = Image.open(os.path.join(OUT, tag + ".png")).convert("RGB")
    return d, im


def key(d, k):
    return next((e for e in d["elements"] if e.get("key") == k), None)


def px(im, x, y):
    sx = im.width / 1440.0
    return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]


d, im = load("u6")
e = key(d, "log-row-1")
print("log-row-1 rect", e["rect"], "fill", e.get("fill"), "px-mid", px(im, e["rect"][0] + 300, e["rect"][1] + 13))
e2 = key(d, "log-row-2")
print("log-row-2 fill", e2.get("fill"), "hover", e2.get("hover"), "px", px(im, e2["rect"][0] + 300, e2["rect"][1] + 13))
e3 = key(d, "log-row-0")
print("log-row-0 fill", e3.get("fill"), "px", px(im, e3["rect"][0] + 300, e3["rect"][1] + 13))
for k in ("git-tab-log", "git-tab-stashes", "git-tab-console", "git-tab-worktrees", "log-filter-branch"):
    x = key(d, k)
    if x:
        print(k, "fill", x.get("fill"), "hover", x.get("hover"), "px", px(im, x["rect"][0] + 8, x["rect"][1] + x["rect"][3] / 2))

d4, im4 = load("u3b")
c = key(d4, "title-bar-close")
print("u3b close press", c.get("press"), "hover", c.get("hover"), "fill", c.get("fill"), "px", px(im4, 1417, 20))
d5, im5 = load("u2p")
r3 = key(d5, "tree-row-3")
print("u2p row3 press", r3.get("press"), "hover", r3.get("hover"), "fill", r3.get("fill"), "px", px(im5, 100, 164))
r1 = key(d5, "tree-row-1")
print("u2p row1 fill", r1.get("fill"), "px", px(im5, 100, 116))

# settings tree rows dark + light from s7 (menu rows) hover pixels
d6, im6 = load("s7")
for k in ("menu-item", "gear-menu"):
    pass
for e in d6["elements"]:
    kk = e.get("key") or ""
    if "menu" in kk and e.get("hover"):
        print("s7 hovered menu elem", kk, e.get("fill"), px(im6, e["rect"][0] + 20, e["rect"][1] + e["rect"][3] / 2))
