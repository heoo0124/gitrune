# hf17a A/B comparison: reads ab/pre/*.tree.json + ab/post/*.tree.json (+ PNGs),
# emits the before/after hex table + results.json (>=10 checks).
# Expectations per S1-PLAN 3.4: opaque chromatic lanes converge to raw spec hexes;
# pure-white/black overlay rows byte-IDENTICAL pre/post (alpha-lane immunity proof).
import io, json, os
from PIL import Image

A = os.path.join(os.environ["TEMP"], "v5h17a", "ab")


def load(v, tag):
    jp = os.path.join(A, v, tag + ".tree.json")
    pp = os.path.join(A, v, tag + ".png")
    d = json.load(io.open(jp, encoding="utf-8")) if os.path.exists(jp) else None
    im = Image.open(pp).convert("RGB") if os.path.exists(pp) else None
    return d, im


def bykey(d, key):
    if not d:
        return None
    for e in d["elements"]:
        if e.get("key") == key:
            return e
    return None


def px(im, x, y):
    if im is None:
        return None
    sx = im.width / 1440.0
    return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


checks = []
table = []


def add(name, ok, obs_pre, obs_post, expect_pre, expect_post, note=""):
    checks.append({"check": name, "pass": bool(ok), "pre": obs_pre, "post": obs_post,
                   "expected_pre": expect_pre, "expected_post": expect_post, "note": note})
    print("%-4s %-30s pre=%s post=%s (pre exp %s / post exp %s)" % (
        "PASS" if ok else "FAIL", name, obs_pre, obs_post, expect_pre, expect_post), flush=True)


# --- row 1: tree-selected DARK lane (log row-1 focused): pre shift(#2a4371)=#718cb2, post #2a4371
dp, imP = load("pre", "a_dark")
dq, imQ = load("post", "a_dark")
r0 = bykey(dp, "log-row-1")
r1 = bykey(dq, "log-row-1")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("tree_selected_dark", pre == "#718cb2ff" and post == "#2a4371ff", pre, post,
    "#718cb2 (shift)", "#2a4371 (spec)", "S1-PLAN 3.4 row 1: dump fill lane")

# --- row 2: tree-selected LIGHT: pre shift(#d0dffe)=#e9f0ff, post #d0dffe
dl, _ = load("pre", "a_light")
dlq, _ = load("post", "a_light")
r0 = bykey(dl, "log-row-1")
r1 = bykey(dlq, "log-row-1")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("tree_selected_light", pre == "#e9f0ffff" and post == "#d0dffeff", pre, post,
    "#e9f0ff (shift)", "#d0dffe (spec)", "S1-PLAN 3.4 row 2 (h16 acceptance lane)")

# --- row 3: inactive lane LIGHT (focus left the list): #e9eaee both shift->identity?
# shift(#e9eaee) = #f5f6f7-ish; pre fill was the shifted value, post raw.
db, _ = load("pre", "b_light")
dbq, _ = load("post", "b_light")
r0 = bykey(db, "log-row-1")
r1 = bykey(dbq, "log-row-1")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("tree_selected_inactive_light", pre == "#f5f6f7ff" and post == "#e9eaeeff", pre, post,
    "#f5f6f7 (shift of #e9eaee)", "#e9eaee (spec)", "inactive lane follows the same law")

# --- row 4: git-tab-log active pill (bg-tab-selected LIGHT #e3ebfe; shift=#f2f6ff)
r0 = bykey(dl, "git-tab-log")
r1 = bykey(dlq, "git-tab-log")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("editor_tab_pill_light", pre == "#f2f6ffff" and post == "#e3ebfeff", pre, post,
    "#f2f6ff (shift)", "#e3ebfe (spec)", "S1-PLAN 3.4 row 4 (light tab lane)")

# --- row 5: git-tab-log pill DARK (#233558; shift=#687e9f)
r0 = bykey(dp, "git-tab-log")
r1 = bykey(dq, "git-tab-log")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("editor_tab_pill_dark", pre == "#687e9fff" and post == "#233558ff", pre, post,
    "#687e9f (shift)", "#233558 (spec)", "S1-PLAN 3.4 dark tab lane")

# --- row 6: caption close HOVER pixel LIGHT: pre near #e3725d, post near #c42b1c
dc, imc = load("pre", "c_light")
dcq, imcq = load("post", "c_light")
e0, e1 = bykey(dc, "title-bar-close"), bykey(dcq, "title-bar-close")
p0 = imc and px(imc, e0["rect"][0] + 8, e0["rect"][1] + e0["rect"][3] / 2)
p1 = imcq and px(imcq, e1["rect"][0] + 8, e1["rect"][1] + e1["rect"][3] / 2)
ok0 = p0 and dsum(p0, "#e3725d") <= 8
ok1 = p1 and dsum(p1, "#c42b1c") <= 8
add("caption_close_hover_pixel", ok0 and ok1, p0, p1, "~#e3725d (shifted red)",
    "~#c42b1c (spec red)", "PNG lane: headline user-visible red")

# --- row 7: caption close HELD pixel: pre #da6d5a-ish(shift of #b3271a), post #b3271a
dd, imd = load("pre", "d_light")
ddq, imdq = load("post", "d_light")
e0, e1 = bykey(dd, "title-bar-close"), bykey(ddq, "title-bar-close")
p0 = imd and px(imd, e0["rect"][0] + 8, e0["rect"][1] + e0["rect"][3] / 2)
p1 = imdq and px(imdq, e1["rect"][0] + 8, e1["rect"][1] + e1["rect"][3] / 2)
ok0 = p0 and dsum(p0, "#da6d5a") <= 10
ok1 = p1 and dsum(p1, "#b3271a") <= 10
add("caption_close_press_pixel", ok0 and ok1, p0, p1, "~#da6d5a (shifted pressed)",
    "~#b3271a (spec pressed)", "press lane beats hover (hf16 wiring, repriced by S-1)")

# --- row 8: stripe-button-project fill (#ffffff29 / #00000020 overlay): IDENTICAL pre/post
r0 = bykey(dp, "stripe-button-project")
r1 = bykey(dq, "stripe-button-project")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("overlay_stripe_fill_identical_dark", pre == post and pre in ("#ffffff29", "#ffffff29ff"), pre, post,
    "#ffffff29", "byte-identical", "S1-PLAN 1.3 overlay invariance: alpha lane immune (dark #ffffff29)")

r0 = bykey(dl, "stripe-button-project")
r1 = bykey(dlq, "stripe-button-project")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("overlay_stripe_fill_identical_light", pre == post and pre.startswith("#00000020"), pre, post,
    "#00000020", "byte-identical", "overlay invariance (light #00000020)")

# --- row 9: workbench-root frame fill DARK (bg-frame #26282c; shift=#6c6e73):
r0 = bykey(dp, "workbench-root")
r1 = bykey(dq, "workbench-root")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("frame_bg_frame_dark", pre == "#6c6e73ff" and post == "#26282cff", pre, post,
    "#6c6e73 (shift)", "#26282c (spec)", "S1-PLAN 3.4: the page/frame chrome reprices too")

# --- row 9b: status-bar fill (bg-elev #212326; shift=#65686c) — theme.rs:588 pin value.
r0 = bykey(dp, "status-bar")
r1 = bykey(dq, "status-bar")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("status_bar_bg_elev_dark", pre == "#65686cff" and post == "#212326ff", pre, post,
    "#65686c (shift)", "#212326 (spec)", "the exact hex_of('bg-elev') pin value paints now")

# --- row 9c: R-3 honesty row — log-row-0 HEAD branch tint (bg_log_current_branch .mix fake).
# Pre = shifted raw-space mix; post = LINEAR-space mix re-encoded (moves toward but not onto
# the CSS in-srgb spec; the mix_srgb repair is hf17b, S1-PLAN 4.3/R-3). Assert it MOVED.
r0 = bykey(dp, "log-row-0")
r1 = bykey(dq, "log-row-0")
pre, post = r0 and r0["fill"], r1 and r1["fill"]
add("branch_tint_r3_moves", pre is not None and post is not None and pre != post, pre, post,
    "shifted raw mix", "linear mix (NOT yet spec: hf17b mix_srgb, R-3 declared)",
    "expected-to-move row: the .mix() operand repricing, bounded by R-3")


# --- row 11: rest-lane pixels DO move where a chrome fill sits under them: the stripe button
# (no selected fill of its own at rest here) samples bg-frame — same reprice law, control row
# proving pixels (not just dumps) moved. (Original "unchanged" premise was wrong: it sampled
# frame chrome, not a TRANSPARENT lane.)
de, ime = load("pre", "e_dark")
deq, imeq = load("post", "e_dark")
e0, e1 = bykey(de, "stripe-button-git"), bykey(deq, "stripe-button-git")
p0 = ime and px(ime, e0["rect"][0] + 15, e0["rect"][1] + 15)
p1 = imeq and px(imeq, e1["rect"][0] + 15, e1["rect"][1] + 15)
add("stripe_pixel_frame_reprice", p0 == "#6c6e73" and p1 == "#26282c", p0, p1,
    "#6c6e73 (shifted bg-frame)", "#26282c (spec bg-frame)",
    "PNG lane moves exactly with the dump lane (pixel-vs-dump cross-check, plan 5.2)")

# --- row 12: TRANSPARENT fixed point: the caption close rest fill stays #00000000 BOTH sides
# (Color::TRANSPARENT is a decode fixed point — sentinel lanes immune). NOTE log-row-0 is NOT
# bare here: in this demo HEAD sits on the current branch, so the branch tint paints (correct
# hf16 lane semantics; the bare-HEAD pin lives in unit h16_log_head_row_paints_nothing).
r0 = bykey(dc, "title-bar-close")
r1 = bykey(dcq, "title-bar-close")
add("transparent_rest_immutable", r0 and r0["fill"] == "#00000000" and r1 and r1["fill"] == "#00000000",
    r0 and r0["fill"], r1 and r1["fill"], "#00000000", "#00000000", "TRANSPARENT fixed point unaffected")

nfail = sum(1 for c in checks if not c["pass"])
summary = {
    "generated": "2026-12-30", "hotfix": "h17a", "plan": "S1-PLAN 5.2 LIVE A/B",
    "pre_exe": "before.exe (HEAD a49e6bf, mtime 2026-12-30 12:22:44, sha B9B716D8...65085)",
    "post_exe": "E:\\rust-target\\debug\\gitrune-desktop.exe (mtime 2026-12-30 13:51:36, sha 5BC800DF...D17E0)",
    "checks": len(checks), "failed": nfail, "results": checks,
    "note": "pre=archived shift expectations from STATE.md/h16 table; post=raw spec per plan 3.4; overlay rows byte-identical prove alpha-lane immunity",
}
json.dump(summary, io.open(os.path.join(os.environ["TEMP"], "v5h17a", "results.json"), "w", encoding="utf-8"), indent=1)
print("SUMMARY checks=%d FAIL=%d" % (len(checks), nfail), flush=True)
