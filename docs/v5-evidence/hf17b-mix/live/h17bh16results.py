# hf17b rerun of the h16 STATE-LANE suite results (identity mode), v5h17b\h16live.
# Same 20 checks as the archived h16results_id2 lane set, with the 17b HONEST updates:
#  - TINT expectation: light --bg-log-current-branch is now the PARSED color-mix token
#    #eff4fd (was the 17a linear-approx #f6f7fd / archived spec-intent note #eff4ff);
#  - lc hover pixel = over(#eff4fd, #000000, 8/255) = #e8ecf5;
#  - submit rest lane byte-stable (accent unchanged) = control.
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h17b", "h16live")


def shift(h):
    # identity post-S-1: raw authored spec hexes paint verbatim.
    h = h.lstrip("#")
    if len(h) == 6:
        return "#%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))
    if len(h) == 8:
        return "#%02x%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), int(h[6:8], 16))
    return "#" + h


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
    f = (e or {}).get("fill")
    if f and len(f) == 9 and f.endswith("ff"):
        return f[:7]
    return f


def over(base, top, alpha):
    b, t = base.lstrip("#"), top.lstrip("#")
    return "#%02x%02x%02x" % tuple(round(int(b[i:i + 2], 16) * (1 - alpha) + int(t[i:i + 2], 16) * alpha)
                                   for i in (0, 2, 4))


checks = []


def add(name, ok, obs, expect, note=""):
    checks.append({"check": name, "pass": bool(ok), "observed": obs, "expected": expect, "note": note})
    print("%-4s %-40s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, expect), flush=True)


SEL, SEL_IN, TINT, HOVER_T, BGH = "#d0dffe", "#e9eaee", "#eff4fd", "#00000008", "#ededed"
CLOSE_H, CLOSE_P, ACCENT = "#c42b1c", "#b3271a", "#3871e1"

# ---- L-A ----
d, im = load("la")
if d:
    r0, r1 = bykey(d, "log-row-0"), bykey(d, "log-row-1")
    add("la_selected_active_lane", r1 and hx(r1) == shift(SEL), r1 and hx(r1),
        shift(SEL), "#6 click focuses list -> active blue (:focus-within)")
    add("la_head_row_no_selection_lane", r0 and (hx(r0) == shift(TINT) or dsum(hx(r0), shift(TINT)) <= 4),
        r0 and hx(r0), "~" + shift(TINT) + " (17b PARSED branch tint, NOT a selection lane)",
        "#6 HEAD row: 17b repaints the tint in CSS in-srgb bytes (was 17a #f6f7fd)")
    if r0 and im:
        p = px(im, r0["rect"][0] + 3.0, r0["rect"][1] + r0["rect"][3] / 2.0)
        add("la_head_pixel_no_blue_plate", dsum(p, shift("#e9eaee")) > 6, p,
            "row padding pixel = tint family, not the old inactive plate", "3px inside the left pad")
else:
    add("la_dump_present", False, None, "la.tree.json", "run failed?")

# ---- L-B ----
d, im = load("lb")
if d:
    r1 = bykey(d, "log-row-1")
    add("lb_selected_inactive_lane", r1 and hx(r1) == shift(SEL_IN), r1 and hx(r1),
        shift(SEL_IN), "#6 lane FLIP by focus tap")
else:
    add("lb_dump_present", False, None, "lb.tree.json", "run failed?")

# ---- L-C ----
d, im = load("lc")
if d and im:
    r0, r1 = bykey(d, "log-row-0"), bykey(d, "log-row-1")
    add("lc_lead_autoselect_inactive", r0 and hx(r0) == shift(SEL_IN), r0 and hx(r0),
        shift(SEL_IN), "#6 boot-selected lead row, list unfocused")
    hv = r1 and r1.get("hover", 0.0)
    add("lc_row_hover_track", hv is not None and hv > 0.9, hv, ">0.9", "#13 pointer on row-1")
    p = px(im, r1["rect"][0] + r1["rect"][2] - 12.0, r1["rect"][1] + r1["rect"][3] / 2.0)
    exp = over(shift(TINT), "#000000", 8.0 / 255.0)  # tree-hover black@8/255 over the tint
    add("lc_row_hover_pixel", dsum(p, exp) <= 6, p, "~" + exp + " (17b tint + tree-hover composite)",
        "tint bytes moved #f6f7fd->#eff4fd; overlay math unchanged")
    exp9 = over("#ffffff", "#000000", 0.09)
    add("lc_hover_not_toolbar_lane", dsum(p, exp9) > 6, p, "clear of toolbar-hover " + exp9, "#13")
else:
    add("lc_dump_present", False, None, "lc.tree.json+png", "run failed?")

# ---- L-D ----
d, im = load("ld")
if d and im:
    c = bykey(d, "title-bar-close")
    add("ld_close_rest_bare", c and c["fill"] == "#00000000", c and c["fill"], "#00000000", "#10 rest bare")
    add("ld_close_tracks", c and c.get("hover", 0) > 0.9 and c.get("press", 0) > 0.9,
        {"hover": c and c.get("hover"), "press": c and c.get("press")}, "hover>0.9 & press>0.9", "#10")
    p = px(im, c["rect"][0] + 8.0, c["rect"][1] + c["rect"][3] / 2.0)
    dp, dh = dsum(p, shift(CLOSE_P)), dsum(p, shift(CLOSE_H))
    add("ld_close_pressed_red", dp < dh and dp <= 12, p,
        "nearer " + shift(CLOSE_P) + " than " + shift(CLOSE_H), "#10 press beats hover")
else:
    add("ld_dump_present", False, None, "ld.tree.json+png", "run failed?")

# ---- L-E ----
d, im = load("le")
if d and im:
    r = bykey(d, "commit-row-1")
    hv = r and r.get("hover", 0.0)
    add("le_commit_row_hover_track", hv is not None and hv > 0.9, hv, ">0.9", "#12")
    p = px(im, r["rect"][0] + 30.0, r["rect"][1] + r["rect"][3] / 2.0)
    add("le_commit_row_hover_pixel", dsum(p, shift(BGH)) <= 4, p, "~" + shift(BGH) + " (solid #ededed)", "#12")
    add("le_hover_strength", dsum(p, over("#ffffff", "#000000", 8.0 / 255.0)) > 12, p,
        "clear of the 3% tree-hover value #f7f7f7 (lanes separated post-S-1)", "honest caveat per h17a")
else:
    add("le_dump_present", False, None, "le.tree.json+png", "run failed?")

# ---- L-F ----
d, im = load("lf")
if d:
    b = bykey(d, "commit-button")
    add("lf_submit_rest_accent", b and dsum(hx(b), shift(ACCENT)) <= 2, b and hx(b),
        "~" + shift(ACCENT), "#9 rest = accent (control: 17b does not move rest)")
    add("lf_submit_wash_dead", b and dsum(hx(b), "#c1d9f8") > 20, b and hx(b),
        "far from pre-fix #c1d9f8", "#9")
    if b and im:
        p = px(im, b["rect"][0] + b["rect"][2] / 2.0, b["rect"][1] + 3.0)
        add("lf_sheen_uniform", dsum(p, hx(b)) <= 8, p, "top band == base fill", "#9 TRANSPARENT sheen")
else:
    add("lf_dump_present", False, None, "lf.tree.json", "run failed?")

# ---- L-G ----
d, im = load("lg")
if d:
    items = [e for e in d["elements"] if e.get("role") == "menuitem"]
    add("lg_menu_open", len(items) > 0, "%d menuitems" % len(items), ">0", "#5 deferred lane")
    sel_blue = [e for e in items if hx(e) in (shift(SEL), SEL)]
    add("lg_no_active_blue_on_items", len(sel_blue) == 0,
        {"menuitems": len(items), "on_active_blue": len(sel_blue)}, "blue==0", "#5")
    r1 = bykey(d, "log-row-1")
    add("lg_selection_lane_under_menu", r1 and hx(r1) in (shift(SEL), shift(SEL_IN)),
        r1 and hx(r1), shift(SEL) + " or " + shift(SEL_IN), "#5")
else:
    add("lg_dump_present", False, None, "lg.tree.json", "run failed?")

runs = json.load(io.open(os.path.join(OUT, "runs.json"), encoding="utf-8"))
nfail = sum(1 for c in checks if not c["pass"])
summary = {"generated": "2026-12-30", "hotfix": "h17b rerun of h16 lanes (identity mode)",
           "exe": runs.get("exe"), "exe_mtime": runs.get("exe_mtime_str"), "exe_sha256": runs.get("exe_sha256"),
           "pids": runs.get("pids"), "never_touched": [4632], "theme": "light (settings.toml)",
           "h17b_note": "branch tint expectations repriced to the PARSED color-mix bytes #eff4fd "
                        "(the h16 tests themselves stay green: they assert token equality both sides); "
                        "submit hover repriced per 17b (rest lane = control)",
           "checks": len(checks), "failed": nfail, "results": checks}
json.dump(summary, io.open(os.path.join(OUT, "results.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY checks=%d FAIL=%d" % (len(checks), nfail), flush=True)
