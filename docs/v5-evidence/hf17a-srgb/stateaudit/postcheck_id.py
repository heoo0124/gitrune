import json, io, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "outpost")


def load(tag):
    d = json.load(io.open(os.path.join(OUT, tag + ".tree.json"), encoding="utf-8"))
    im = Image.open(os.path.join(OUT, tag + ".png")).convert("RGB")
    return d, im


def key(d, k):
    return next((e for e in d["elements"] if e.get("key") == k), None)


def px(im, x, y):
    sx = im.width / 1440.0
    return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]


# predicted "raw-stored" hexes for the fixed lanes (theme.rs parse_hex still stores /255)
def enc(x):
    return 1.055 * (x ** (1 / 2.4)) - 0.055 if x > 0.0031308 else 12.92 * x


def shift(h):
    # S-1/hf17a: post-fix paints raw authored spec hexes; identity.
    h = h.lstrip("#")
    if len(h) == 6:
        return "#%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))
    if len(h) == 8:
        return "#%02x%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), int(h[6:8], 16))
    return "#" + h
d, im = load("ptab")
for e in d["elements"]:
    k = e.get("key", "") or ""
    if k.startswith("editor-tab-") and e.get("role") == "tab":
        print("ptab", k, "fill", e.get("fill"), "border", e.get("borderColor"),
              "hover", e.get("hover"), "px", px(im, e["rect"][0] + 8, e["rect"][1] + 14))
print(" expect active fill", shift("e3ebfe"), "(bg-tab-selected L shifted)  border", shift("a7c5ff"))

d, im = load("pstripe")
for k in ("stripe-button-project", "stripe-button-commit", "stripe-button-git", "stripe-button-notifications"):
    e = key(d, k)
    if e:
        print("pstripe", k, "fill", e.get("fill"), "hover", e.get("hover"), "sel", e.get("selected"),
              "px", px(im, e["rect"][0] + 15, e["rect"][1] + 15))
print(" expect ACTIVE fill", shift("00000020"), "over island", )

d, im = load("pgit")
for k in ("git-tab-log", "git-tab-changes", "git-tab-console", "log-row-1", "log-row-2"):
    e = key(d, k)
    if e:
        print("pgit", k, "fill", e.get("fill"), "hover", e.get("hover"), "px",
              px(im, e["rect"][0] + 8, e["rect"][1] + e["rect"][3] / 2))
print(" expect git-tab-log fill", shift("e3ebfe"))
