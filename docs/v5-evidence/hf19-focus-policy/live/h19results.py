# Hotfix-19 results: A/B dumps + PNG pixels -> results.json. Light mode (dark only for tg).
# shift(spec hex) = the shell's honest painted lane (S-1, same as hf16).
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h19", "live")
checks = []


def add(name, ok, obs, expect, note=""):
    checks.append({"check": name, "pass": bool(ok), "observed": obs, "expected": expect, "note": note})
    print("%-4s %-44s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, expect), flush=True)


def enc(x):
    return 1.055 * (x ** (1 / 2.4)) - 0.055 if x > 0.0031308 else 12.92 * x


def shift(h):
    # POST-hf17a ORACLE: S-1 fixed parse_hex (rune::hex decode), so painted fills dump the RAW
    # spec hex — hf16's linear-encode shift() is stale (its la..lg lanes re-verified this way:
    # log row measured #d0dffe == spec, see v5-log 17a section). Identity kept as a name so the
    # token table below stays readable.
    return h.lower()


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


def over(base, top, alpha):
    b, t = base.lstrip("#"), top.lstrip("#")
    return "#%02x%02x%02x" % tuple(round(int(b[i:i + 2], 16) * (1 - alpha) + int(t[i:i + 2], 16) * alpha)
                                   for i in (0, 2, 4))


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


def hx(e):
    f = (e or {}).get("fill")
    if f and len(f) == 9 and f.endswith("ff"):
        return f[:7]
    return f


# Light spec tokens (tokens.css:455/684/685/686/687/688/675):
SEL, SEL_IN = shift("#d0dffe"), shift("#e9eaee")
# Dark spec (tokens.css:35/350/351/356/357/358/338):
D_SEL, D_CHIP_OLD, D_CHIP_NEW = shift("#2a4371"), shift("#2a4371"), shift("#2e4d89")

# ---- TA: tree click focuses host -> ACTIVE blue (regression lane, both binaries must agree).
d, _ = load("o-ta"); dn, _ = load("n-ta")
if d and dn:
    a, b = hx(bykey(d, "tree-row-1")), hx(bykey(dn, "tree-row-1"))
    add("ta_tree_click_active_both", a == SEL and b == SEL, "%s / %s" % (a, b), SEL,
        "#7 focused selection lane (click WRITE fires in old AND new — the click lane itself is unchanged)")

# ---- TB: tree click then LOG click steals focus: new tree row -> INACTIVE, old stays ACTIVE.
d, _ = load("o-tb"); dn, _ = load("n-tb")
if d and dn:
    a, b = hx(bykey(d, "tree-row-1")), hx(bykey(dn, "tree-row-1"))
    add("tb_tree_blur_inactive_new", b == SEL_IN, b, SEL_IN + " (shift of #e9eaee)",
        "#7 Tree.module.css:72-78 inactive lane — pre-fix always-active (old observed " + a + ")")
    add("tb_tree_old_always_active", a == SEL, a, SEL,
        "old binary proves the BUG (selection stayed blue after focus left)")
    # hf16 log lane identity: log row under focus = active in BOTH.
    la, lb = hx(bykey(d, "log-row-1")), hx(bykey(dn, "log-row-1"))
    add("tb_hf16_log_lane_identity", la == SEL and lb == SEL, "%s / %s" % (la, lb), SEL,
        "h16 #6 rerun: focused log row unchanged by #7 (identity — its own field)")

# ---- TC: context menu + pointer move onto Cut: NEW row = pinned selection blue (armed),
# OLD row = kit grey hover only (no selected lane).
d, _ = load("o-tc"); dn, imn = load("n-tc")
if d and dn:
    a, b = hx(bykey(d, "tree-menu-cut")), hx(bykey(dn, "tree-menu-cut"))
    blue_new = b is not None and dsum(b, SEL) <= 10  # over(hover 3%, #d0dffe) lands within ~8
    grey_old = a is not None and (a == "#00000008" or a in (None, "None") or dsum(a, SEL) > 40 or a.endswith("08"))
    add("tc_menu_armed_blue_new", blue_new, b, "~" + SEL + " (armed = pinned bg_tree_selected)",
        "#5 pointer-arm lane; grey_old=" + str(a))
    add("tc_menu_old_no_arm_lane", not (a and dsum(a, SEL) <= 10), a, "NOT the selection blue (kit grey only)",
        "#5 A/B: pre-fix armed rows never entered the blue lane (h16 lg gap now closed)")
    if imn:
        r = bykey(dn, "tree-menu-cut")["rect"]
        p = px(imn, r[0] + r[2] - 24, r[1] + r[3] / 2.0)
        exp_px = over(SEL, "#000000", 8.0 / 255.0)  # .hover(t.bg_tree_hover) overlay over the armed pin
    add("tc_armed_pixel_blue", dsum(p, exp_px) <= 8, p, "~" + exp_px + " (pinned blue + 3.1% hover veil)", "PNG cross-check")

# ---- TD/TE: stripe open + hovered == selected ONLY (new) vs tints further (old).
do, imo = load("o-td"); dno, imn = load("n-td"); dbase, imb = load("o-te"); dnbase, imnb = load("n-te")
if do and dno:
    r = bykey(dno, "stripe-button-project")["rect"]
    cx_, cy_ = r[0] + r[2] / 2.0, r[1] + r[3] - 6.0
    p_hov_new, p_rest_new = px(imn, cx_, cy_), px(imnb, cx_, cy_)
    p_hov_old, p_rest_old = px(imo, cx_, cy_), px(imb, cx_, cy_)
    add("td_stripe_hover_open_suppressed_new", dsum(p_hov_new, p_rest_new) <= 3,
        "%s vs %s" % (p_hov_new, p_rest_new), "hover pixel == rest pixel (overlay OFF)",
        "#16 ToolWindows.module.css:271-274")
    add("td_stripe_old_tints_under_hover", dsum(p_hov_old, p_rest_old) > 3,
        "%s vs %s" % (p_hov_old, p_rest_old), "old: hover overlay DARKENS the open stripe further",
        "A/B proves the difference is real (Δ=" + str(dsum(p_hov_old, p_rest_old)) + ")")
    add("td_stripe_rest_selected_identity", p_rest_new == p_rest_old or dsum(p_rest_new, p_rest_old) <= 2,
        "%s / %s" % (p_rest_new, p_rest_old), "F2 rest lane byte-stable", "regression (h16 F2)")

# ---- TG (dark): filter chip active repriced bg_selected #2a4371 -> bg_toolbar_selected #2e4d89.
d, _ = load("o-tg"); dn, _ = load("n-tg")
if d and dn:
    a, b = hx(bykey(d, "log-toggle-regex")), hx(bykey(dn, "log-toggle-regex"))
    add("tg_chip_active_toolbar_selected_new", b == D_CHIP_NEW, b, D_CHIP_NEW + " (shift of #2e4d89)",
        "#8 compensation: Button.module.css:101-102 aria-pressed = --bg-toolbar-selected; old=" + str(a))
    add("tg_chip_old_was_bg_selected", a == D_CHIP_OLD, a, D_SEL + " == old pressed=bg_selected #2a4371",
        "honest reprice Δ=(#2a4371→#2e4d89, +4/+10/+24)")

# ---- UA: remotes card, NO input -> unfocused chosen row: new INACTIVE, old ACTIVE.
d, _ = load("o-ua"); dn, _ = load("n-ua")
if d and dn:
    a, b = hx(bykey(d, "remotes-row-origin")), hx(bykey(dn, "remotes-row-origin"))
    add("ua_dialog_unfocused_inactive_new", b == SEL_IN, b, SEL_IN, "#7 List.module.css:61-63 dialog gate")
    add("ua_dialog_old_always_active", a == SEL, a, SEL, "old proves the pre-fix always-active dialog lane")

# ---- UB: stash list, NO row click -> active row unfocused: new INACTIVE, old ACTIVE.
d, _ = load("o-ub"); dn, _ = load("n-ub")
if d and dn:
    a, b = hx(bykey(d, "stash-row-0")), hx(bykey(dn, "stash-row-0"))
    add("ub_stash_unfocused_inactive_new", b == SEL_IN, b, SEL_IN, "#7 stash gate (old painted bg_selected " + str(a) + " == same hex #d0dffe)")
    add("ub_stash_old_active", a == SEL, a, SEL, "old: t.bg_selected rest lane, focus-blind")

# ---- TH: remotes click -> focus WRITE fires, row becomes ACTIVE (new).
dn, _ = load("n-th")
if dn:
    b = hx(bykey(dn, "remotes-row-upstream"))
    add("th_dialog_click_active", b == SEL, b, SEL, "#7 click focuses listbox host, active lane returns")

# ---- UC: menu open, pointer never on a row -> NO armed fill (clean close of tc).
dn, _ = load("n-uc")
if dn:
    b = hx(bykey(dn, "tree-menu-cut"))
    add("uc_menu_no_arm_leak", b is None or dsum(b, SEL) > 40, b, "no selection-blue fill without pointer arm",
        "#5 arm is pointer-driven only (keyboard roving = declared gap)")

fails = [c for c in checks if not c["pass"]]
with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"checks": checks, "pass": len(checks) - len(fails), "fail": len(fails),
               "never_touched": [20596]}, f, indent=1)
print("TOTAL %d checks / %d FAIL" % (len(checks), len(fails)), flush=True)
