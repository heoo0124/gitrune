import json, io, os
from PIL import Image

for OUT in (os.path.join(os.environ["TEMP"], "vstate"),):
    def load(tag):
        d = json.load(io.open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8"))
        im = Image.open(os.path.join(OUT, tag + ".png")).convert("RGB")
        return d, im

    def px(im, x, y):
        sx = im.width / 1440.0
        return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]

    for tag in ("v1tab", "v2stripe", "v3git", "v5nav"):
        p = os.path.join(OUT, tag + ".tree.json")
        if not os.path.exists(p):
            print(tag, "MISSING")
            continue
        d, im = load(tag)
        print("=====", tag)
        for e in d["elements"]:
            k = e.get("key", "") or ""
            if k.startswith("editor-tab-") and e.get("role") == "tab" or k.startswith("stripe-button") or k.startswith("git-tab") or k.startswith("welcome-nav"):
                r = e["rect"]
                print("  ", k, "fill", e.get("fill"), "border", e.get("borderColor"),
                      "hover", e.get("hover"), "px", px(im, r[0] + min(10, r[2] / 2), r[1] + r[3] / 2))
    err = os.path.join(OUT, "v4welcome.err.txt")
    if os.path.exists(err):
        print("v4welcome err tail:", io.open(err).read().strip().splitlines()[-1])
