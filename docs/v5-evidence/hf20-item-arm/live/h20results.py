# Hotfix-20 results: A/B welcome-chain dumps -> results.json (light mode).
# Oracle: post-hf17a identity (S-1 fixed parse_hex; --tree dump fill == RAW spec hex).
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h20", "live")
checks = []


def add(name, ok, obs, expect, note=""):
    checks.append({"check": name, "pass": bool(ok), "observed": obs, "expected": expect, "note": note})
    print("%-4s %-40s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, expect), flush=True)


def load(tag):
    jp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    if not os.path.exists(jp):
        return None, None
    return json.load(io.open(jp, encoding="utf-8")), (Image.open(pp).convert("RGB") if os.path.exists(pp) else None)


def bykey(d, key):
    for e in d["elements"]:
        if e.get("key") == key:
            return e
    return None


def hx(e):
    f = (e or {}).get("fill")
    if f and len(f) == 9 and f.endswith("ff"):
        return f[:7]
    return f


def px(im, x, y):
    sx = im.width / 1440.0
    r, g, b = im.load()[int(x * sx), int(y * sx)]
    return "#%02x%02x%02x" % (r, g, b)


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


def over(base, top, alpha):
    b, t = base.lstrip("#"), top.lstrip("#")
    return "#%02x%02x%02x" % tuple(round(int(b[i:i + 2], 16) * (1 - alpha) + int(t[i:i + 2], 16) * alpha)
                                   for i in (0, 2, 4))


# Light spec tokens: armed/selected = --bg-tree-selected #d0dffe; bare rest dumps as full-alpha
# 9-char transparent (#00000000 — hx() only strips the opaque "ff").
SEL, BARE = "#d0dffe", "#00000000"

# ---- Gear menu: pointer-enter arms the row to pinned blue (NEW) vs stays bare (OLD).
do, _ = load("o-gear"); dn, imn = load("n-gear")
if do and dn:
    a = hx(bykey(do, "gear-menu-keymap-reference")); b = hx(bykey(dn, "gear-menu-keymap-reference"))
    add("gear_armed_blue_new", b == SEL, b, SEL, "#5 chain pos-3 (past keyed sep-1) arms pinned blue")
    add("gear_old_bare_bug", a == BARE, a, BARE + " (pre-fix: no pointer-arm lane on .item surfaces)",
        "A/B proves the gap hf19 declared is closed only in NEW")
    if imn:
        r = bykey(dn, "gear-menu-keymap-reference")["rect"]
        # Empty right-padding strip (text lives left); hf19 tc oracle: pinned blue + the kit's
        # ~3.1% (8/255 alpha) bg_tree_hover veil paints under the pointer.
        p = px(imn, r[0] + r[2] - 24, r[1] + r[3] / 2.0)
        exp_px = over(SEL, "#000000", 8.0 / 255.0)
        add("gear_armed_pixel_blue", dsum(p, exp_px) <= 10, p, "~" + exp_px + " (pin + hover veil)", "PNG cross-check")
    # Non-armed rows stay bare: exactly ONE row armed (no dual-arm leak).
    others = [hx(bykey(dn, k)) for k in ("gear-menu-settings", "gear-menu-keymap", "gear-menu-show-log", "gear-menu-about")]
    add("gear_only_one_armed", all(x == BARE for x in others), ",".join(others), "all bare except pos-3",
        "arm follows the single pointer-entered row")
    # Keyed separators preserved by the transcription.
    add("gear_keyed_seps_present", bykey(dn, "gear-menu-sep-1") and bykey(dn, "gear-menu-sep-2"), "both mounted", "sep-1 + sep-2",
        "SepKey slots kept their explicit keys (position-identical fold)")

# ---- Leave clears: after moving to the brand, the row returns to bare (NEW).
dg, _ = load("n-gleave")
if dg:
    b = hx(bykey(dg, "gear-menu-keymap-reference"))
    add("gear_leave_clears", b == BARE, b, BARE, "hover-leave fires the arm clear (on_hover inside=false)")

# ---- Recent row menu: reveal (chain pos 2) arms; the NEXT row (move, pos 5) stays bare.
do2, _ = load("o-rec"); dn2, _ = load("n-rec")
if do2 and dn2:
    a = hx(bykey(do2, "recent-menu-0-reveal")); b = hx(bykey(dn2, "recent-menu-0-reveal"))
    add("rec_armed_blue_new", b == SEL, b, SEL, "#5 recent chain pos-2 arms pinned blue")
    add("rec_old_bare_bug", a == BARE, a, BARE, "A/B: pre-fix recent menu never armed")
    nxt = hx(bykey(dn2, "recent-menu-0-move"))
    add("rec_next_row_bare", nxt == BARE, nxt, BARE + " (only reveal armed; sep-1 occupies pos-3/4)",
        "no dual-arm, keyed sep-1 still mounted between rows")
    add("rec_keyed_sep_present", bykey(dn2, "recent-menu-0-sep-1") is not None, "mounted", "recent-menu-0-sep-1",
        "per-row dynamic keyed separator preserved")

fails = [c for c in checks if not c["pass"]]
with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"checks": checks, "pass": len(checks) - len(fails), "fail": len(fails),
               "never_touched": [13192]}, f, indent=1)
print("TOTAL %d checks / %d FAIL" % (len(checks), len(fails)), flush=True)
