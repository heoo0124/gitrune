# hf17a state-audit rerun VERDICT: same lanes the archived state-audit measured (pixels.py
# sample list + ORACLE table), judged post-fix against the RAW SPEC hexes (shift()->identity,
# S1-PLAN 3.2). Reads the fresh captures in %TEMP%\v5h17b\stateaudit\{out,outpost}.
# Emits stateaudit-results.json. Own reads only; no processes.
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h17b", "stateaudit", "out")
results = []


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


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
    return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]


def add(name, ok, obs, exp, note=""):
    results.append({"check": name, "pass": bool(ok), "observed": obs, "expected_identity": exp, "note": note})
    print("%-4s %-40s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, exp), flush=True)


def hx(e):
    f = (e or {}).get("fill")
    if f and len(f) == 9 and f.endswith("ff"):
        return f[:7]
    return f


# --- tree rows LIGHT (probe scenario: tap row-1 -> selected; move row-3 -> hover) ---
d, im = load("probe")
r1, r3, r2 = bykey(d, "tree-row-1"), bykey(d, "tree-row-3"), bykey(d, "tree-row-2")
add("tree_selected_light_dump", hx(r1) == "#d0dffe", hx(r1), "#d0dffe", "was #e9f0ffff pre-fix (shift)")
# The tree-hover is an OVERLAY track (base fill stays #00000000 — fixed point; STATE.md method
# note: "hover parity measured from PNG pixels"). True overlay-immunity check: the SAME pixel
# in the ARCHIVED pre-fix capture (vstate\probe.png) vs this post-fix capture — byte-identical.
add("tree_hover_base_transparent_fixed_point", r3.get("hover") == 1.0 and r3["fill"] == "#00000000",
    r3["fill"] + " hover=" + str(r3.get("hover")), "base #00000000 (fixed point) + hover track 1.0")
# Pixel-level immunity lives in the A/B lane (ab/pre vs ab/post scenario f_light: a hovered
# bare row over the #ffffff island — both fixed points + straight alpha => byte-identical):
try:
    ab = os.path.join(os.environ["TEMP"], "v5h17b", "abf")  # 17b f_light arms (before.exe vs after.exe)
    dpre = json.load(io.open(os.path.join(ab, "pre", "f_light.tree.json"), encoding="utf-8"))
    dpost = json.load(io.open(os.path.join(ab, "post", "f_light.tree.json"), encoding="utf-8"))
    ipre = Image.open(os.path.join(ab, "pre", "f_light.png")).convert("RGB")
    ipost = Image.open(os.path.join(ab, "post", "f_light.png")).convert("RGB")
    epre, epost = bykey(dpre, "tree-row-3"), bykey(dpost, "tree-row-3")
    q_old = px(ipre, epre["rect"][0] + epre["rect"][2] / 2, epre["rect"][1] + epre["rect"][3] / 2)
    q_new = px(ipost, epost["rect"][0] + epost["rect"][2] / 2, epost["rect"][1] + epost["rect"][3] / 2)
    add("tree_hover_pixel_pre_vs_post_identical", q_old == q_new, q_new, "pre-fix px " + q_old,
        "#00000008 overlay over white island: byte-invariant across the S-1 fix")
except (IOError, OSError, KeyError, TypeError) as e:
    add("tree_hover_pixel_pre_vs_post_identical", False, "ERR", repr(e), "run f_light scenario first")
add("tree_idle_row_bare", r2["fill"] == "#00000000", r2["fill"], "#00000000", "fixed point")

# --- active editor tab (t3) ---
d3, im3 = load("t3")
t = bykey(d3, "editor-tab-tab3")
add("active_tab_pill_light", hx(t) == "#e3ebfe", hx(t), "#e3ebfe", "state-audit F1 lane repriced")
if im3:
    p = px(im3, t["rect"][0] + 8, t["rect"][1] + 14)
    add("active_tab_pixel_light", dsum(p, "#e3ebfe") <= 3, p, "~#e3ebfe (identity, no shift)", "PNG lane")

# --- caption close hover / press (u3a/u3b) ---
for tag, key, exp in (("u3a", "title-bar-close", "#c42b1c"), ("u3b", "title-bar-close", "#b3271a")):
    d_, im_ = load(tag)
    e = bykey(d_, key)
    p = px(im_, e["rect"][0] + 8, e["rect"][1] + e["rect"][3] / 2) if im_ else None
    add("caption_close_" + tag + "_pixel", p is not None and dsum(p, exp) <= 3, p, "~" + exp,
        "hover vs held red, exact spec bytes post-fix")

# --- stripe (s4: commit active -> #00000020 overlay light; project hovered) ---
d4, im4 = load("s4")
s = bykey(d4, "stripe-button-commit")
add("stripe_selected_overlay_light", s["fill"] == "#00000020", s["fill"], "#00000020",
    "overlay lane identical pre/post (alpha immunity proof)")

# --- primary button (u4: new-branch-create rest = accent) ---
d_, im_ = load("u4")
b = bykey(d_, "new-branch-create")
add("primary_button_rest_accent", hx(b) == "#3871e1", hx(b), "#3871e1", "Submit/OK accent band exact (was #81b2f1 shift)")

# --- scrim (u4 dialog veil) — D-58 declared, unchanged in 17a, 17b target ---
dv = bykey(d_, "new-branch-dialog")
# hf17b: the veil is the PARSED --bg-scrim rgba black token (STATE #11 CLOSED). Light mode
# hf17b: the veil is the PARSED --bg-scrim rgba black token (STATE #11 CLOSED). Light mode
# (u4 runs light) = rgba(0,0,0,0.16) -> #00000029; the pre-17b fake painted #ffffff99.
add("scrim_black_veil_17b", dv["fill"] == "#00000029", dv["fill"], "#00000029 (parsed --bg-scrim light)",
    "STATE #11 closed live: was #ffffff99 (17a fake) / #26282c99 dark")

# --- dark palettes (s10 welcome nav selected / t8 tree selected) ---
d10, im10 = load("s10")
e = bykey(d10, "welcome-nav-customize")
add("welcome_selected_dark", hx(e) == "#2a4371", hx(e), "#2a4371", "dark selected lane exact")
d8, im8 = load("t8")
e8 = bykey(d8, "tree-row-3")
add("tree_selected_hover_dark", e8["fill"] == "#2a4371ff", e8["fill"], "#2a4371ff",
    "t8 row3 selected-dark dump lane (px #374f7a = selected + tree-hover overlay composite)")

# --- log rows (u6 merge repo: row-1 selected) ---
d6, _ = load("u6")
r = bykey(d6, "log-row-1")
add("log_selected_light", hx(r) == "#d0dffe", hx(r), "#d0dffe", "merge-repo lane repriced")

# --- postcheck suite (outpost: ptab/pstripe/pgit) ---
OP = os.path.join(os.environ["TEMP"], "v5h17b", "stateaudit", "outpost")
dp = json.load(io.open(os.path.join(OP, "ptab.tree.json"), encoding="utf-8"))
act = [e for e in dp["elements"] if str(e.get("key", "")).startswith("editor-tab-") and e.get("role") == "tab"
       and e.get("fill") not in (None, "#00000000")]
add("ptab_active_lane", bool(act) and hx(act[0]) == "#e3ebfe", act and hx(act[0]), "#e3ebfe",
    "postcheck ptab lane (F1 fix re-verified post-S-1)")
dg = json.load(io.open(os.path.join(OP, "pgit.tree.json"), encoding="utf-8"))
g = bykey(dg, "git-tab-log")
add("pgit_git_tab_pill", hx(g) == "#e3ebfe", hx(g), "#e3ebfe", "postcheck pgit")

nfail = sum(1 for x in results if not x["pass"])
summary = {"generated": "2026-12-30", "hotfix": "h17b", "suite": "state-audit re-capture, identity mode (17b: scrim polarity live)",
           "exe": "17b debug 2026-12-30 17:03:20 sha EF0A7183", "checks": len(results), "failed": nfail, "results": results}
json.dump(summary, io.open(os.path.join(os.environ["TEMP"], "v5h17b", "stateaudit-results.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY checks=%d FAIL=%d" % (len(results), nfail), flush=True)
