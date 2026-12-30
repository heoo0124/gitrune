# hf22 pixel digest: pane-inactive stand-in (a2/a3) + find-match painting (b1/b2), pre vs post.
import io, json, os
from PIL import Image
from collections import Counter

OUT = os.path.join(os.environ["TEMP"], "v5h22")

SPEC = {
    "bg_editor_selection": {"dark": "#214283", "light": "#a6d2ff"},
    "bg_editor_selection_inactive": {"dark": "#1d3460", "light": "#c9e3ff"},
    "bg_search_match": {"dark": "#ba9752", "light": "#fee6b1"},
    "bg_search_match_current": {"dark": "#f2c55c", "light": "#fcd47e"},
}

# es-demo app.py at 1440x900 scale 2 (README/pixels.py geometry): text starts x~327, row0 y88-106,
# ROW_H 22 (light rows), selection gesture selects lines 2..4 (y110 tap, Home+Shift+Down x3+End).
SELZONE = (330, 124, 460, 142)  # a mid selected line, away from glyph-heavy x range
NONSEL = (330, 178, 460, 196)   # a line below the selection


def png(tag):
    p = os.path.join(OUT, tag + ".png")
    return Image.open(p).convert("RGB") if os.path.exists(p) else None


def region_mode(tag, x0, y0, x1, y1, note=""):
    im = png(tag)
    if not im:
        print("%s NO PNG" % tag, flush=True)
        return None
    s = im.width / 1440.0
    c = Counter()
    for yy in range(int(y0 * s), int(y1 * s), 2):
        for xx in range(int(x0 * s), int(x1 * s), 2):
            c[im.load()[xx, yy]] += 1
    (r, g, b), n = c.most_common(1)[0]
    h = "#%02x%02x%02x" % (r, g, b)
    top = ["#%02x%02x%02x x%d" % (p[0], p[1], p[2], k) for p, k in c.most_common(4)]
    print("%-10s mode[%d,%d,%d,%d] = %s  top: %s  %s" % (tag, x0, y0, x1, y1, h, " ".join(top), note), flush=True)
    return h


def scanline_rows(tag, y0, y1, note=""):
    """Count text rows whose 22px band contains a mode of the given kind (rough quad census)."""
    im = png(tag)
    if not im:
        print("%s NO PNG" % tag, flush=True)
        return {}
    s = im.width / 1440.0
    res = {}
    for name, hx in [("sel_inactive", SPEC["bg_editor_selection_inactive"]),
                     ("search", SPEC["bg_search_match"]),
                     ("current", SPEC["bg_search_match_current"])]:
        want = {pal: tuple(int(h[1:3 + 2 * i], 16) for i in range(3)) for pal, h in hx.items()}
        pal = None
        rows = 0
        y = int(88 * s)
        band = max(2, int(22 * s) - 4)
        while y < im.height and y < int(y1 * s):
            hit = 0
            for p in (want["dark"], want["light"]):
                c = 0
                for xx in range(int(327 * s), int(900 * s), 3):
                    if im.load()[xx, y + band // 2] == p:
                        c += 1
                if c > 8:
                    hit = c
                    pal = "dark" if p == want["dark"] else "light"
            if hit:
                rows += 1
            y += int(22 * s)
        res[name] = {"rows": rows, "palette_guess": pal}
    print("%-10s scan %s %s" % (tag, note, json.dumps(res)), flush=True)
    return res


print("== a1 (focused select, regression guard) ==")
for side in ("pre", "post"):
    region_mode(side + "-a1", *SELZONE, side + " a1 sel zone (expect ACTIVE lane both)")
print("== a2 light: pane-inactive ==")
for side in ("pre", "post"):
    region_mode(side + "-a2", *SELZONE, side + " a2 light dimmed zone")
    scanline_rows(side + "-a2", 88, 500, side + " a2 light")
print("== a3 dark: pane-inactive ==")
for side in ("pre", "post"):
    region_mode(side + "-a3", *SELZONE, side + " a3 dark dimmed zone")
    scanline_rows(side + "-a3", 88, 500, side + " a3 dark")
print("== b1 light find 'value' ==")
for side in ("pre", "post"):
    scanline_rows(side + "-b1", 88, 560, side + " b1 light")
    region_mode(side + "-b1", 327, 88, 700, 106, side + " b1 line0 (def func_1(value): match 'value')")
print("== b2 dark find ==")
for side in ("pre", "post"):
    scanline_rows(side + "-b2", 88, 560, side + " b2 dark")
