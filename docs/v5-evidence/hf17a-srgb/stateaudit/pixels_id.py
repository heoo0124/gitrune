# Pixel-state digest: sample PNGs at element rects to measure composited hover/press/selected
# colors (dump `fill` = base only; overlays composite at paint). Reports vs oracle: true CSS hex
# and the shell's predicted "gamma-shifted" hex (srgb_encode(byte/255)) proving parse_hex bug.
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "out")
DEM = os.path.join(os.environ["TEMP"], "v5demo")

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
def load(tag):
    jp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    if not (os.path.exists(jp) and os.path.exists(pp)):
        return None, None
    d = json.load(io.open(jp, encoding="utf-8"))
    im = Image.open(pp).convert("RGB")
    return d, im

def bykey(d, key):
    for e in d["elements"]:
        if e.get("key") == key:
            return e
    return None

def px(im, x, y):
    # logical -> device px is x2 only if the png is 2880 wide
    sx = im.width / 1440.0
    r, g, b = im.load()[int(x * sx), int(y * sx)]
    return "#%02x%02x%02x" % (r, g, b)

def sample(tag, key, dx=0.5, dy=0.5, avoid_text=True):
    d, im = load(tag)
    if not d:
        print("%-4s %-24s NO ARTIFACT" % (tag, key))
        return
    e = bykey(d, key)
    if not e:
        print("%-4s %-24s NO ELEMENT" % (tag, key))
        return
    x, y, w, h = e["rect"]
    # pick a point likely inside the row but left of the label text (12px from left)
    pxx = x + (12 if avoid_text else w * dx)
    pyy = y + h * dy
    col = px(im, pxx, pyy)
    print("%-4s %-26s rect(%d,%d,%d,%d) fill=%s hover=%s press=%s -> px %s | shift=%s" % (
        tag, key, x, y, w, h, e.get("fill"), e.get("hover"), e.get("press"), col,
        shift(e.get("fill") or "#000000")))

print("--- tree rows (light) ---")
sample("probe", "tree-row-1")   # selected
sample("probe", "tree-row-3")   # hovered
sample("probe", "tree-row-2")   # idle
print("--- tabs (light) ---")
sample("t3", "editor-tab-tab3", avoid_text=False)   # active
sample("t3", "editor-tab-tab2", avoid_text=False)   # idle/hovered?
sample("u7", "editor-tab-tab2", avoid_text=False)   # hovered by coords
print("--- caption close (light) ---")
sample("u3a", "title-bar-close")
sample("u3b", "title-bar-close")
sample("probe", "title-bar-close")
print("--- stripe (light) ---")
sample("s4", "stripe-button-project")  # ACTIVE (open window)
sample("s4", "stripe-button-commit")   # hovered?
sample("probe", "stripe-button-project")
print("--- menu items (light) ---")
sample("u2", "tree-menu-cut")     # hovered
sample("u2", "tree-menu-new")     # arrow-active?
sample("u2", "tree-menu-copy")    # rest
print("--- primary button (light) ---")
sample("u4d", "new-branch-create")
sample("u4", "new-branch-create")
sample("u4", "new-branch-cancel")
print("--- dialog scrim (light) ---")
sample("u4", "new-branch-dialog", avoid_text=False)
print("--- log rows (light, merge repo) ---")
sample("u6", "log-row-1")   # selected
sample("u6", "log-row-2")   # hovered
sample("u6", "log-row-0")   # head?
print("--- welcome dark (s10) ---")
sample("s10", "welcome-nav-customize")  # selected dark
sample("s10", "welcome-nav-projects")   # hovered dark
print("--- tree dark (t8) ---")
sample("t8", "tree-row-1")
sample("t8", "tree-row-3")
print("--- commit rows (light) ---")
sample("s9", "commit-row-1")
print("--- ORACLE shifted table ---")
for name, h in [("bg-tree-hover L", "#ffffff08"), ("bg-tree-hover D", "#ffffff10"),
                ("bg-tree-selected L", "#d0dffe"), ("bg-tree-selected D", "#2a4371"),
                ("bg-tab-selected L", "#e3ebfe"), ("bg-tab-selected D", "#233558"),
                ("border-tab-selected D", "#2e4d89"), ("bg-hover L", "#ededed"),
                ("bg-toolbar-pressed D", "#ffffff29"), ("caption-close-hover", "#c42b1c"),
                ("caption-close-pressed", "#b3271a"), ("accent", "#3871e1"),
                ("bg-scrim", "#00000073")]:
    print("  %-24s css %s -> shell-render-if-raw %s" % (name, h, shift(h)))
