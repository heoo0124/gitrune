# Digest every vstate dump: per-element STATE snapshots vs expected token hexes.
# Emits oracle-cites-raw.txt (reference rule per surface) + measured rows json.
import json, io, os, sys

OUT = os.path.join(os.environ["TEMP"], "vstate")
MODE = {"s1": "light", "s2": "light", "s3": "light", "s4": "light", "s5": "light",
        "s6": "light", "s7": "light", "s8": "dark", "s9": "light", "s10": "dark",
        "t1": "light", "t2": "light", "t3": "light", "t6": "light", "t8": "dark"}

def enc(x):
    return 1.055 * (x ** (1 / 2.4)) - 0.055 if x > 0.0031308 else 12.92 * x

def shift(h):
    """sRGB token hex -> what Color::hex() prints when theme.rs stores raw/255 as linear."""
    h = h.lstrip("#")
    if len(h) == 8:
        rgb, a = h[:6], h[6:]
    else:
        rgb, a = h, "ff"
    b = [int(rgb[i:i + 2], 16) for i in (0, 2, 4)]
    return "#%02x%02x%02x%s" % (tuple(round(enc(v / 255.0) * 255) for v in b) + (int(a, 16),))

# Expected token per (mode, lane) in true sRGB, and the shell's rendered (shifted) value.
ORACLE = {
    "tree.hover":   {"light": "#ffffff08", "dark": "#ffffff10", "css": "tokens.css:686 / :352 --bg-tree-hover"},
    "tree.selected":{"light": "#d0dffe", "dark": "#2a4371", "css": "tokens.css:684 / :350 --bg-tree-selected"},
    "tab.selected": {"light": "#e3ebfe", "dark": "#233558", "css": "tokens.css:678 / :344 --bg-tab-selected"},
    "tab.border":   {"light": "#a7c5ff", "dark": "#2e4d89", "css": "tokens.css:679 / :345 --border-tab-selected"},
    "tool.hover":   {"light": "#ffffff17", "dark": "#ffffff17", "css": "tokens.css:348/:687 --bg-toolbar-hover (ALPHA, theme-independent)"},
    "toolbar.pressed": {"light": "#00000020", "dark": "#ffffff29", "css": "tokens.css:357/:688 --bg-toolbar-pressed"},
    "caption.hover": {"light": "#c42b1c", "dark": "#c42b1c", "css": "tokens.css:438 --caption-close-hover"},
    "caption.press": {"light": "#b3271a", "dark": "#b3271a", "css": "tokens.css:439 --caption-close-pressed"},
    "menu.active":  {"light": "#d0dffe", "dark": "#2a4371", "css": "Menu.module.css:29-31 .active = --bg-tree-selected"},
    "stripe.hover": {"light": "#00000012", "dark": "#ffffff17", "css": "tokens.css:674/:337 --bg-stripe-hover"},
    "stripe.sel":   {"light": "#00000020", "dark": "#ffffff29", "css": "tokens.css:675/:338 --bg-stripe-selected"},
}

rows = []
for tag in sorted(os.listdir(OUT)):
    if not tag.endswith(".tree.json"):
        continue
    name = tag[:-10]
    d = json.load(io.open(os.path.join(OUT, tag), encoding="utf-8"))
    els = d["elements"]
    for e in els:
        k = e.get("key") or ""
        if not k:
            continue
        rec = {"tag": name, "key": k, "path": e["path"], "fill": e.get("fill"),
               "border": e.get("borderColor"), "hover": e.get("hover"),
               "press": e.get("press"), "opacity": e.get("opacity"),
               "focus": e.get("focused"), "focusVisible": e.get("focusVisible"),
               "disabled": e.get("disabled"), "sel": e.get("itemSelected") or e.get("selected"),
               "shadows": e.get("shadows")}
        rows.append(rec)

json.dump(rows, io.open(os.path.join(OUT, "state-rows.json"), "w", encoding="utf-8"), indent=0)
print("rows:", len(rows))
# Report interesting rows: any hover/press/disabled/focusVisible or nontransparent fill on stateful keys
for r in rows:
    k = r["key"]
    if any(x is not None for x in (r["hover"], r["press"], r["focusVisible"])) or r["disabled"] or \
       (r["fill"] not in (None, "#00000000")) and any(t in k for t in
        ("row", "tab", "menu", "button", "ok", "create", "cancel", "chip", "filter", "card", "overlay", "item", "nav")):
        print(json.dumps({x: r[x] for x in ("tag", "key", "fill", "border", "hover", "press", "focusVisible", "disabled", "sel", "opacity") if r[x] is not None}))
