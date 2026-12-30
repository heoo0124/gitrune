# V5 EDSTATE digest: read one or more --tree dumps + PNGs and report every color-ish field
# for the editor/diff/console lanes, plus PNG pixel probes with the S-1 gamma law.
import io, json, os, sys
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "vedit")
ENC = lambda x: 1.055 * (x ** (1 / 2.4)) - 0.055 if x > 0.0031308 else 12.92 * x


def shift(h):
    h = (h or "").lstrip("#")
    rgb = h[:6]
    if len(rgb) < 6:
        return "?"
    b = [int(rgb[i:i + 2], 16) for i in (0, 2, 4)]
    return "#%02x%02x%02x" % tuple(round(ENC(v / 255.0) * 255) for v in b)


def load(tag):
    jp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    if not os.path.exists(jp):
        return None, None
    d = json.load(io.open(jp, encoding="utf-8-sig"))
    im = Image.open(pp).convert("RGB") if os.path.exists(pp) else None
    return d, im


def bykey(d, key):
    return [e for e in d["elements"] if str(e.get("key")) == key]


COLOR_KEYS = ("fill", "color", "borderColor", "caret", "selection", "hover", "press",
              "focused", "focusVisible", "opacity", "label", "rect", "path")


def show(tag, keys, px=(), contain=()):
    d, im = load(tag)
    if not d:
        print("%s: NO DUMP" % tag)
        return
    print("### %s  (elements=%d)" % (tag, len(d["elements"])))
    seen = set()
    for e in d["elements"]:
        k = str(e.get("key") or "")
        p = str(e.get("path") or "")
        hit = k in keys or any(c in k or c in p for c in contain)
        if not hit:
            continue
        keep = {kk: e[kk] for kk in COLOR_KEYS if kk in e and e[kk] not in (None, False)}
        if str(keep) in seen:
            continue
        seen.add(str(keep))
        print("  ", json.dumps(keep, ensure_ascii=False)[:240])
    if im:
        sc = im.width / 1440.0
        for (x, y, note) in px:
            r, g, b = im.load()[int(x * sc), int(y * sc)]
            print("   px (%d,%d) = #%02x%02x%02x  %s" % (x, y, r, g, b, note))


# caret hunt: does any element carry caret/selection fields or a caret-ish key?
def caret_hunt(tag):
    d, im = load(tag)
    if not d:
        print("%s: NO DUMP" % tag)
        return
    for e in d["elements"]:
        extra = {k: v for k, v in e.items() if k not in
                 ("key", "path", "rect", "role", "label", "text", "children", "depth")}
        k = str(e.get("key") or "")
        if any(t in str(extra) for t in ("caret", "selection")) or "caret" in k.lower():
            print("CARET-HIT", tag, k, json.dumps(extra, ensure_ascii=False)[:300])


if __name__ == "__main__":
    pass
