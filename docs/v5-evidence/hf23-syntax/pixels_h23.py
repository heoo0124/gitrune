# hf23 pixel lanes: syntax inks pre (kit oklch) vs post (tokens) on es-demo app.py.
# Zones are logical-point rects inside the code editor (tree: code-editor 286,80,1114,780;
# text row0 baseline band y=88, ROW_H 22; glyph x from the hf22 README geometry: text x0~327,
# ~7.2 pt/char at 1440x900 scale 2). Mode colour over stroke-core pixels: pixels >= 60
# (per-channel) away from the local background, modal across the zone.
import json, os
from collections import Counter
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h23")

BG = {"light": [(255, 255, 255)], "dark": [(25, 26, 28), (49, 51, 53)]}  # --bg-editor island + the dark current-line band (#313335 measured)

# token -> (x0,y0,x1,y1) logical points, from app.py layout (monospace ~7.2pt/char, x0=327):
# line0 "def func_1(value):"          line1 "    total = value * 1 + 12"   line2 "    return total  # comment 1"
ZONES = {
    "keyword(def)":   (327, 88, 349, 104),
    "function":       (356, 88, 411, 104),
    "param(value)":   (418, 88, 461, 104),
    "number(1+12)":   (474, 110, 554, 126),
    "comment":        (456, 132, 590, 148),
}

# spec values (tokens.css :516-570 light / :111-166 dark)
SPEC = {
    "light": {"keyword(def)": "#0033b3", "function": "#00627a", "param(value)": "#080808",
              "number(1+12)": "#1750eb", "comment": "#8c8c8c"},
    "dark":  {"keyword(def)": "#cf8e6d", "function": "#56a8f5", "param(value)": "#bcbec4",
              "number(1+12)": "#2aacb8", "comment": "#7a7e85"},
}


def px(tag, zone, pal):
    p = os.path.join(OUT, tag + ".png")
    if not os.path.exists(p):
        return None, "NO PNG"
    im = Image.open(p).convert("RGB")
    s = im.width / 1440.0
    x0, y0, x1, y1 = zone
    c = Counter()
    bgs = BG[pal]
    for yy in range(int(y0 * s), int(y1 * s)):
        for xx in range(int(x0 * s), int(x1 * s)):
            r, g, b = im.load()[xx, yy]
            if all(abs(r - bg[0]) + abs(g - bg[1]) + abs(b - bg[2]) >= 60 for bg in bgs):
                c[(r, g, b)] += 1
    if not c:
        return None, "no ink pixels"
    (r, g, b), n = c.most_common(1)[0]
    return "#%02x%02x%02x" % (r, g, b), "n=%d top=%s" % (n, [("#%02x%02x%02x" % k, v) for k, v in c.most_common(3)])


rows = []
for side in ("pre", "post"):
    for (tag, pal) in (("c1", "light"), ("c2", "dark")):
        name = "%s-%s" % (side, tag)
        for zone, (x0, y0, x1, y1) in ZONES.items():
            got, note = px(name, (x0, y0, x1, y1), pal)
            want = SPEC[pal][zone]
            ok = got is not None and got == want
            rows.append({"side": side, "palette": pal, "lane": zone, "spec": want,
                         "measured": got, "note": note, "exact": bool(ok)})
            print("%-8s %-6s %-14s spec=%s got=%s %s %s" % (
                name, pal, zone, want, got, "EXACT" if ok else "DIFF", note), flush=True)

with open(os.path.join(OUT, "pixels.json"), "w", encoding="utf-8") as f:
    json.dump(rows, f, indent=1)
ex = sum(1 for r in rows if r["side"] == "post" and r["exact"])
de = sum(1 for r in rows if r["side"] == "pre" and r["exact"])
print("POST exact %d/%d 路 PRE exact %d/%d" % (ex, len(rows) // 2, de, len(rows) // 2))

