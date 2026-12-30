# V5 EDSTATE pixel digest: PNG probes for caret/selection/syntax inks vs oracle (post-S-1: byte-exact).
import io, json, os, sys
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "vedit")
sc = None


def png(tag):
    p = os.path.join(OUT, tag + ".png")
    if not os.path.exists(p):
        return None
    return Image.open(p).convert("RGB")


def at(tag, x, y, note=""):
    im = png(tag)
    if not im:
        print("%s NO PNG" % tag)
        return None
    s = im.width / 1440.0
    r, g, b = im.load()[int(x * s), int(y * s)]
    h = "#%02x%02x%02x" % (r, g, b)
    print("%-4s (%4d,%4d) = %s  %s" % (tag, x, y, h, note), flush=True)
    return h


def region_mode(tag, x0, y0, x1, y1, note=""):
    """Most common color in a region (avoids glyph antialiasing)."""
    from collections import Counter
    im = png(tag)
    if not im:
        print("%s NO PNG" % tag)
        return None
    s = im.width / 1440.0
    c = Counter()
    for yy in range(int(y0 * s), int(y1 * s), 2):
        for xx in range(int(x0 * s), int(x1 * s), 2):
            c[im.load()[xx, yy]] += 1
    (r, g, b), n = c.most_common(1)[0]
    h = "#%02x%02x%02x" % (r, g, b)
    top = ["#%02x%02x%02x x%d" % (p[0], p[1], p[2], k) for p, k in c.most_common(4)]
    print("%-4s mode[%d,%d,%d,%d] = %s  top: %s  %s" % (tag, x0, y0, x1, y1, h, " ".join(top), note), flush=True)
    return h


print("== e1a vs e1b caret blink (README '# shop' line0 y88-106, caret at col1 x~327?) ==")
# caret unknown x: sample a strip of the active-line first row where caret sits at text start
for tag in ("e1a", "e1b"):
    region_mode(tag, 327, 88, 340, 106, tag + " caret-zone L0")
print("== e2 active selection band (line1 'line2' y106-124 / line2 y124-142) ==")
region_mode("e2", 330, 124, 460, 142, "e2 selection line2 (sel L2..L3)")
region_mode("e2", 330, 106, 460, 124, "e2 non-sel line1")
region_mode("e2", 321, 88, 460, 106, "e2 line0 '# shop' ink-zone")
print("== e3 inactive selection same zone ==")
region_mode("e3", 330, 124, 460, 142, "e3 inactive sel zone")
print("== e4 gutter-drag selection ==")
region_mode("e4", 330, 124, 460, 142, "e4 sel after gutter drag")
region_mode("e4", 300, 128, 318, 142, "e4 gutter cell over sel line")
print("== e7 dark selection + canvas ==")
region_mode("e7", 330, 124, 460, 142, "e7 dark sel zone")
region_mode("e7", 500, 160, 900, 180, "e7 dark canvas below doc")
region_mode("e7", 400, 88, 470, 106, "e7 dark '# shop' ink zone")
print("== e8 dark caret zone ==")
region_mode("e8", 327, 88, 340, 106, "e8 caret-zone dark")
print("== editor canvas vs island (light e1a): host strip below text ==")
region_mode("e1a", 500, 300, 900, 340, "e1a canvas strip")
region_mode("e1a", 400, 88, 470, 106, "e1a '# shop' heading ink zone")
print("== find bar e5: bar bg + field + count ==")
d = json.load(io.open(os.path.join(OUT, "e5.tree.json"), encoding="utf-8-sig"))
for e in d["elements"]:
    k = str(e.get("key") or "")
    if k.startswith("find"):
        print("  ", json.dumps({c: e[c] for c in ("key", "fill", "color", "borderColor", "rect") if c in e}, ensure_ascii=False)[:200])
