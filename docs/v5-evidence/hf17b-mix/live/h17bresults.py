# hf17b live A/B results: before.exe (17a) vs after.exe (17b) dumps + PNG pixels -> results.json
# Lanes: scrim polarity (STATE #11), current-branch tint (color-mix parse), submit hover
# (accent-hover parse), overlay controls byte-stability. Identity expectations = spec hexes.
import io, json, os
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h17b", "live")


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


def luma(h):
    h = h.lstrip("#")
    return int(h[0:2], 16) + int(h[2:4], 16) + int(h[4:6], 16)


def ch(h, i):
    return int(h.lstrip("#")[i:i + 2], 16)


checks = []


def add(name, ok, obs, expect, note=""):
    checks.append({"check": name, "pass": bool(ok), "observed": obs, "expected": expect, "note": note})
    print("%-4s %-40s obs=%s exp=%s" % ("PASS" if ok else "FAIL", name, obs, expect), flush=True)


# ---- SC rim polarity: new-branch dialog (log-tool-new-branch opens {key}-dialog w_full scrim)
for sfx in ("d", "l"):
    dpre, ipre = load("branch-%s-pre" % sfx)
    dpost, ipost = load("branch-%s-post" % sfx)
    want = "#00000073" if sfx == "d" else "#00000029"
    oldfake = "#26282c99" if sfx == "d" else "#ffffff99"
    e_pre = bykey(dpre, "new-branch-dialog") if dpre else None
    e_post = bykey(dpost, "new-branch-dialog") if dpost else None
    add("scrim_dump_pre_%s" % sfx, e_pre and e_pre.get("fill") == oldfake,
        e_pre and e_pre.get("fill"), oldfake + " (17a fake: bg_popup.alpha(0.6))",
        "STATE #11 before-side evidence (light mode: WHITE wash)")
    add("scrim_dump_post_%s" % sfx, e_post and e_post.get("fill") == want,
        e_post and e_post.get("fill"), want + " (parsed --bg-scrim rgba black veil)",
        "STATE #11 closed on the dump lane")
    if e_pre and e_post and ipre and ipost:
        r = e_post["rect"]
        # sample the scrim OUTSIDE the card: 6px inside the dialog's top-left = over chrome
        p_pre = px(ipre, r[0] + 6.0, r[1] + 6.0)
        p_post = px(ipost, r[0] + 6.0, r[1] + 6.0)
        # derive the page-under-scrim B from the pre pixel (pre = B*(1-.6) + .6*fake) and
        # predict post = B*(1-veil_alpha): polarity AND value judged per-channel (tolerance 8).
        fa = 0.6
        veil = 0.45 if sfx == "d" else 0.16
        exp = {}
        for i in (0, 2, 4):
            B = (ch(p_pre, i) - fa * ch(oldfake, i)) / (1 - fa)
            B = min(255.0, max(0.0, B))
            exp[i] = int(round(B * (1 - veil)))
        exp_hex = "#%02x%02x%02x" % (exp[0], exp[2], exp[4])
        d_exp = max(abs(ch(p_post, i) - exp[i]) for i in (0, 2, 4))
        ok = luma(p_post) < luma(p_pre) and d_exp <= 8
        add("scrim_pixel_darkening_%s" % sfx, ok, "pre %s -> post %s" % (p_pre, p_post),
            "~%s (page under black veil) and DARKER than pre" % exp_hex,
            "STATE #11 PNG lane: pre light-wash BRIGHTENED / no-dim, post dims")

# ---- current-branch tint (log rows on main): pre = 17a linear-mix, post = parsed srgb bytes
TINT = {"d": ("#1d2a4b", "#1b212c"), "l": ("#f6f7fd", "#eff4fd")}
for sfx in ("d", "l"):
    dpre, _ = load("log-%s-pre" % sfx)
    dpost, im = load("log-%s-post" % sfx)
    old, new = TINT[sfx]
    row = None
    if dpost:
        for k in ("log-row-0", "log-row-2", "log-row-3"):
            e = bykey(dpost, k)
            f = e and (e.get("fill") or "#00000000")
            if f and f[:7] == new[:7] and f.endswith("ff"):
                row = (k, e)
                break
    # dump lane: find ANY log row whose post fill == the parsed tint
    fills_pre = [bykey(dpre, k) and (bykey(dpre, k).get("fill") or "")[:7] for k in ("log-row-0", "log-row-2", "log-row-3")] if dpre else []
    fills_post = [bykey(dpost, k) and (bykey(dpost, k).get("fill") or "")[:7] for k in ("log-row-0", "log-row-2", "log-row-3")] if dpost else []
    add("branch_tint_dump_pre_%s" % sfx, old in fills_pre, fills_pre,
        "contains %s (17a linear-operand mix)" % old, "before-side lane of the R-3 drift")
    add("branch_tint_dump_post_%s" % sfx, new in fills_post and old not in fills_post, fills_post,
        "contains %s (parsed color-mix in srgb)" % new, "drift corrected on the live lane")
    if row and im:
        k, e = row
        r = e["rect"]
        p = px(im, r[0] + 6.0, r[1] + r[3] / 2.0)  # left pad: tint surface, off the graph lane
        add("branch_tint_pixel_%s" % sfx, dsum(p, new) <= 6, p, "~%s (spec in-srgb bytes)" % new,
            "PNG lane for row %s" % k)

# ---- submit hover (accent-hover parse): commit button hover composites the overlay; compare
# against the rest fill and the two candidate hover bytes (old linear #6888e2 vs spec #4f81e2)
dpre, ipre = load("commit-d-pre")
dpost, ipost = load("commit-d-post")
bpre = bykey(dpre, "commit-button") if dpre else None
bpost = bykey(dpost, "commit-button") if dpost else None
add("submit_rest_identical", bpre and bpost and bpre.get("fill") == bpost.get("fill") and (bpost.get("fill") or "").startswith("#3871e1"),
    {"pre": bpre and bpre.get("fill"), "post": bpost and bpost.get("fill")},
    "#3871e1ff both sides (rest = accent, byte-stable control)", "post-h17a control lane")
if bpre and bpost and ipre and ipost:
    rpre, rpost = bpre["rect"], bpost["rect"]
    ppre = px(ipre, rpre[0] + rpre[2] / 2.0, rpre[1] + 3.0)   # top band: off the label ink
    ppost = px(ipost, rpost[0] + rpost[2] / 2.0, rpost[1] + 3.0)
    # hover overlay rides the animated track: require the POST hover pixel nearer the spec
    # in-srgb lane than the OLD linear lane, and that rest!=hover moved vs pre.
    add("submit_hover_reprice", dsum(ppost, "#3871e1") > 2 and dsum(ppost, "#4f81e2") < dsum(ppost, "#6888e2"),
        {"pre_hover_px": ppre, "post_hover_px": ppost},
        "post hover pixel between rest #3871e1 and nearer #4f81e2 than old linear #6888e2",
        "86/14 srgb byte-space hover (STATE #9 repriced; unit pins #4f81e2)")
else:
    add("submit_hover_reprice", False, None, "hover flights present", "flight missing")

# ---- overlay byte-stability controls (pure-white/black overlays: gamma fixed points)
for sfx, keys in (("d", ("git-tab-log", "stripe-button-git")), ("l", ("git-tab-log", "stripe-button-git"))):
    dpre, _ = load("log-%s-pre" % sfx)
    dpost, _ = load("log-%s-post" % sfx)
    same = True
    vals = {}
    for k in keys:
        f1 = bykey(dpre, k) and bykey(dpre, k).get("fill")
        f2 = bykey(dpost, k) and bykey(dpost, k).get("fill")
        vals[k] = (f1, f2)
        same = same and f1 is not None and f1 == f2
    add("overlay_stable_%s" % sfx, same, vals, "identical pre/post fills (overlay family)",
        "tab pill #233558/#e3ebfe + stripe #ffffff29 lanes never moved")

runs = json.load(io.open(os.path.join(OUT, "runs.json"), encoding="utf-8"))
nfail = sum(1 for c in checks if not c["pass"])
summary = {"generated": "2026-12-30", "hotfix": "h17b",
           "exes": {k: os.path.basename(v["path"]) for k, v in runs["exes"].items()},
           "pre_sha": "5BC800DF33B665227E20FDB8313635C360DE8A2BC8786B5028CFD304C94D17E0",
           "post_sha": "EF0A718389EDBDC63C42CA5EC08DAE2FD3F19DC54077098FEF5EBCC364FD7A85",
           "pids": runs["pids"], "never_touched": [4632],
           "checks": len(checks), "failed": nfail, "results": checks}
json.dump(summary, io.open(os.path.join(OUT, "results.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY checks=%d FAIL=%d" % (len(checks), nfail), flush=True)
