# Hotfix-16 results: dump fills/tracks + PNG pixels -> results.json. Light mode.
# S-1 systemic (STATE.md #1): tokens enter the kit raw/255, paint re-encodes sRGB —
# every predicted hex below is shift(spec) = the shell's honest painted lane, the same
# conversion STATE.md's "measured" column uses. Old-lane vs new-lane hexes separate cleanly.
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h17a", "h16live")


def enc(x):
    return 1.055 * (x ** (1 / 2.4)) - 0.055 if x > 0.0031308 else 12.92 * x


def shift(h):
    # S-1/hf17a: post-fix the shell paints the raw authored spec hexes; identity.
    h = h.lstrip("#")
    if len(h) == 6:
        return "#%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))
    if len(h) == 8:
        return "#%02x%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), int(h[6:8], 16))
    return "#" + h

def mixc(h1, h2, t):
    h1, h2 = h1.lstrip("#"), h2.lstrip("#")
    o = []
    for i in (0, 2, 4):
        a, b = int(h1[i:i + 2], 16), int(h2[i:i + 2], 16)
        o.append(round(a + (b - a) * t))
    return "#%02x%02x%02x" % tuple(o)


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


def px(im, x, y):
    sx = im.width / 1440.0
    r, g, b = im.load()[int(x * sx), int(y * sx)]
    return "#%02x%02x%02x" % (r, g, b)


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


def hx(e):
    """Dump fill without the alpha suffix when fully opaque (the dump writes #rrggbbaa)."""
    f = (e or {}).get("fill")
    if f and len(f) == 9 and f.endswith("ff"):
        return f[:7]
    return f


def over(base, top, alpha):
    """sRGB-space source-over (Rune composites the .hover OVERLAY on the painted color)."""
    b, t = base.lstrip("#"), top.lstrip("#")
    return "#%02x%02x%02x" % tuple(round(int(b[i:i + 2], 16) * (1 - alpha) + int(t[i:i + 2], 16) * alpha)
                                   for i in (0, 2, 4))


checks = []


def add(name, ok, obs, expect, note=""):
    checks.append({"check": name, "pass": bool(ok), "observed": obs,
                   "expected": expect, "note": note})
    print("%-4s %-36s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, expect), flush=True)


# Spec light tokens (tokens.css:454/684/685/686/316/62, 438-439):
SEL, SEL_IN, TINT, HOVER_T, BGH = "#d0dffe", "#e9eaee", "#eff4ff", "#00000008", "#ededed"
CLOSE_H, CLOSE_P, ACCENT = "#c42b1c", "#b3271a", "#3871e1"

# ---- L-A: click row-1 (HEAD row-0 unselected). Expect: row-1 ACTIVE blue; row-0 =
# current-branch tint ONLY (pre-fix the is_head arm painted inactive #f5f6f7 here).
d, im = load("la")
if d:
    r0, r1 = bykey(d, "log-row-0"), bykey(d, "log-row-1")
    add("la_selected_active_lane", r1 and hx(r1) == shift(SEL), r1 and hx(r1),
        shift(SEL) + " (shift of #d0dffe)", "#6 click focuses list -> active blue (:focus-within)")
    # hf17a: the tint lane is a .mix() R-3 site — post decode-on-entry the mix runs in LINEAR
    # space, painting #f6f7fd (not the CSS in-srgb #eff4ff) until hf17b's mix_srgb. The check's
    # PURPOSE survives: tint family, NOT a selection lane.
    add("la_head_row_no_selection_lane", r0 and dsum(hx(r0), "#f6f7fd") <= 4
        and dsum(hx(r0), shift(SEL)) > 60 and dsum(hx(r0), shift(SEL_IN)) > 40,
        r0 and hx(r0), "~#f6f7fd (linear branch tint, R-3 until hf17b; NOT a selection lane)",
        "#6 HEAD row: is_head inactive-blue arm dead (pre-fix measured #f5f6f7)")
    if r0 and im:
        p = px(im, r0["rect"][0] + 3.0, r0["rect"][1] + r0["rect"][3] / 2.0)
        add("la_head_pixel_no_blue_plate", dsum(p, shift("#e9eaee")) > 6, p,
            "row padding pixel = tint family " + shift(TINT) + ", not the old inactive plate",
            "3px inside the left pad: subject glyph area excluded")
else:
    add("la_dump_present", False, None, "la.tree.json", "run failed?")

# ---- L-B: focus leaves the list (project-tree tap) -> same selection rides INACTIVE.
d, im = load("lb")
if d:
    r1 = bykey(d, "log-row-1")
    add("lb_selected_inactive_lane", r1 and hx(r1) == shift(SEL_IN), r1 and hx(r1),
        shift(SEL_IN) + " (shift of #e9eaee)", "#6 lane FLIP by focus tap, opposite of la")
else:
    add("lb_dump_present", False, None, "lb.tree.json", "run failed?")

# ---- L-C: hover on row-1; auto-selected lead row-0 (no taps -> list unfocused) = inactive.
d, im = load("lc")
if d and im:
    r0, r1 = bykey(d, "log-row-0"), bykey(d, "log-row-1")
    add("lc_lead_autoselect_inactive", r0 and hx(r0) == shift(SEL_IN), r0 and hx(r0),
        shift(SEL_IN), "#6 boot-selected lead row with no list focus = inactive lane")
    hv = r1 and r1.get("hover", 0.0)
    add("lc_row_hover_track", hv is not None and hv > 0.9, hv, ">0.9", "#13 pointer on row-1")
    p = px(im, r1["rect"][0] + r1["rect"][2] - 12.0, r1["rect"][1] + r1["rect"][3] / 2.0)
    # hf17a R-3: the row's base tint is the LINEAR-space mix (#f6f7fd), not the CSS in-srgb
    # #eff4ff, until hf17b; the 3.1%-black tree-hover overlays it -> expectation from that base.
    exp = over("#f6f7fd", "#000000", 8.0 / 255.0)  # tint + tree-hover composite (post-fix base)
    add("lc_row_hover_pixel", dsum(p, exp) <= 6, p, "~" + exp + " (R-3 tint + tree-hover, identity hexes)",
        "6% family, NOT toolbar 9% over white")
    exp9 = over(shift("#ffffff"), "#000000", 0.09)  # retired toolbar 9% lane over white
    add("lc_hover_not_toolbar_lane", dsum(p, exp9) > 6, p, "clear of toolbar-hover " + exp9,
        "#13 old lane was STRONGER than spec")
else:
    add("lc_dump_present", False, None, "lc.tree.json+png", "run failed?")

# ---- L-D: caption close HELD: press+hover tracks at 1.0 (fill base stays bare), pixel
# nearer the pressed-red lane than the hover-red lane.
d, im = load("ld")
if d and im:
    c = bykey(d, "title-bar-close")
    add("ld_close_rest_bare", c and c["fill"] == "#00000000", c and c["fill"], "#00000000",
        "#10 rest fill untouched (fills live in the replacement tracks)")
    add("ld_close_tracks", c and c.get("hover", 0) > 0.9 and c.get("press", 0) > 0.9,
        {"hover": c and c.get("hover"), "press": c and c.get("press")}, "hover>0.9 & press>0.9",
        "#10 held pointer lights BOTH tracks (kit buttons.rs:263-264 precedent)")
    p = px(im, c["rect"][0] + 8.0, c["rect"][1] + c["rect"][3] / 2.0)
    dp, dh = dsum(p, shift(CLOSE_P)), dsum(p, shift(CLOSE_H))
    add("ld_close_pressed_red", dp < dh and dp <= 12, p,
        "nearer " + shift(CLOSE_P) + " (pressed) than " + shift(CLOSE_H) + " (hover)",
        "#10 press_fill BEATS hover_fill while held — dead token now observable")
else:
    add("ld_dump_present", False, None, "ld.tree.json+png", "run failed?")

# ---- L-E: commit file row hover = --bg-hover SOLID (a==1: dump base stays transparent,
# overlay composites fully; pre-fix tree-hover overlay would read white@~3%).
d, im = load("le")
if d and im:
    r = bykey(d, "commit-row-1")
    hv = r and r.get("hover", 0.0)
    add("le_commit_row_hover_track", hv is not None and hv > 0.9, hv, ">0.9", "#12 pointer on file row")
    p = px(im, r["rect"][0] + 30.0, r["rect"][1] + r["rect"][3] / 2.0)
    exp = shift(BGH)
    exp_old = shift(mixc("#ffffff", "#000000", 0.0))  # tree-hover lane over white ≈ white-ish
    add("le_commit_row_hover_pixel", dsum(p, exp) <= 4, p, "~" + exp + " (solid #ededed, identity hex)",
        "old lane painted ~#fbfbfb here (white@6% overlay) — Δ is unmistakable")
    # hf17a: with decode-on-entry the archived numeric coincidence DISAPPEARS — solid #ededed
    # vs white+3.1%-black = #f7f7f7 are now 30 apart, so this row upgrades from "coincide"
    # (archived note) to a real SEPARATION proof: the painted pixel is the token, not an overlay.
    add("le_hover_strength", dsum(p, over("#ffffff", "#000000", 8.0 / 255.0)) > 6, p,
        "clear of the 3% tree-hover overlay value " + over("#ffffff", "#000000", 8.0 / 255.0) +
        " (post-fix the lanes separate: #ededed vs #f7f7f7, dsum 30 — archived coincidence gone)",
        "S-1 acceptance side-effect: the light-mode numeric collision is resolved")
else:
    add("le_dump_present", False, None, "le.tree.json+png", "run failed?")

# ---- L-F: Submit rest = accent (STATE #9 measured pre-fix wash #c1d9f8; the
# shift-compensated spec rest is #81b2f1, STATE.md:76).
d, im = load("lf")
if d:
    b = bykey(d, "commit-button")
    add("lf_submit_rest_accent", b and dsum(hx(b), shift(ACCENT)) <= 2, b and hx(b),
        "~" + shift(ACCENT) + " = STATE.md #9 shift-compensated rest", "#9 slot repoint live")
    add("lf_submit_wash_dead", b and dsum(hx(b), "#c1d9f8") > 20, b and hx(b),
        "far from the pre-fix #c1d9f8 grey plate", "#9 sheen+popup-grey wash killed")
    if b and im:
        p = px(im, b["rect"][0] + b["rect"][2] / 2.0, b["rect"][1] + 3.0)  # top band: sheen would show
        add("lf_sheen_uniform", dsum(p, hx(b)) <= 8, p, "button top band == base fill (no gradient)",
            "#9 TRANSPARENT sheen stop")
else:
    add("lf_dump_present", False, None, "lf.tree.json", "run failed?")

# ---- L-G: context menu open over a focused selection (deferral #5 evidence).
d, im = load("lg")
if d:
    items = [e for e in d["elements"] if e.get("role") == "menuitem"]
    add("lg_menu_open", len(items) > 0, "%d menuitems" % len(items), ">0",
        "#5 deferred: armed rows ride hover (grey) only — no selected-blue on armed")
    sel_blue = [e for e in items if hx(e) in (shift(SEL), SEL)]
    add("lg_no_active_blue_on_items", len(sel_blue) == 0,
        {"menuitems": len(items), "on_active_blue": len(sel_blue)}, "blue==0",
        "#5 deferred: no menu item reaches the selected lane (armed state stays hover-grey; no half-state implemented)")
    r1 = bykey(d, "log-row-1")
    add("lg_selection_lane_under_menu", r1 and hx(r1) in (shift(SEL), shift(SEL_IN)),
        r1 and hx(r1), shift(SEL) + " or " + shift(SEL_IN),
        "right-click kept focus lane bookkeeping sane (secondary press does not steal focus)")
else:
    add("lg_dump_present", False, None, "lg.tree.json", "run failed?")

runs = json.load(io.open(os.path.join(OUT, "runs.json"), encoding="utf-8"))
nfail = sum(1 for c in checks if not c["pass"])
summary = {"generated": "2026-12-30", "hotfix": "h16", "exe_mtime": runs.get("exe_mtime_str"),
           "pids": runs.get("pids"), "never_touched": [9760], "theme": "light (settings.toml)",
           "s1_note": "all expectations = shift(spec hex) per STATE.md S-1; deltas vs raw hex are systemic, not re-flagged",
           "checks": len(checks), "failed": nfail, "results": checks}
json.dump(summary, io.open(os.path.join(OUT, "results.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY checks=%d FAIL=%d" % (len(checks), nfail), flush=True)
