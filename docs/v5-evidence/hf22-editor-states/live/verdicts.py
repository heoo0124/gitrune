# hf22 unified verdicts: trees (role=mark quads) + PNG modes, pre vs post, all 10 arms.
import json, os
from collections import Counter
from PIL import Image

OUT = os.path.join(os.environ["TEMP"], "v5h22")
R = []


def add(cid, desc, detail, ok):
    R.append({"id": cid, "desc": desc, "detail": detail, "verdict": "PASS" if ok else "FAIL"})
    print("%-6s %-52s %s" % ("PASS" if ok else "FAIL", desc, detail), flush=True)


def marks(tag):
    p = os.path.join(OUT, tag + ".tree.json")
    if not os.path.exists(p):
        return None
    j = json.load(open(p, encoding="utf-8"))
    return [e for e in j.get("elements", []) if e.get("role") == "mark"]


def focused_key(tag):
    p = os.path.join(OUT, tag + ".tree.json")
    j = json.load(open(p, encoding="utf-8"))
    return [e.get("key") for e in j["elements"] if e.get("focused")]


def px(tag):
    im = Image.open(os.path.join(OUT, tag + ".png")).convert("RGB")
    return im


def mode(im, box):
    s = im.width / 1440.0
    c = Counter()
    for yy in range(int(box[1] * s), int(box[3] * s), 2):
        for xx in range(int(box[0] * s), int(box[2] * s), 2):
            c[im.load()[xx, yy]] += 1
    (r, g, b), n = c.most_common(1)[0]
    return "#%02x%02x%02x" % (r, g, b)


SELZONE = (330, 124, 460, 142)

# --- Item 1: pane-inactive stand-in (a-series) ---
m = marks("post-a1")
add("A1a", "post a1 focused: no stand-in mark (live quad owns)", "marks=%d" % len(m), len(m) == 0)
add("A1b", "post a1 focused: live ACTIVE quad pixel #a6d2ff (regression guard)",
    "mode=%s" % mode(px("post-a1"), SELZONE), mode(px("post-a1"), SELZONE) == "#a6d2ff")
add("A1c", "pre a1 focused: same active pixel (both sides equal)",
    "mode=%s" % mode(px("pre-a1"), SELZONE), mode(px("pre-a1"), SELZONE) == "#a6d2ff")

m2 = marks("post-a2")
ok2 = len(m2) == 1 and m2[0]["fill"] == "#c9e3ffff"
add("A2a", "post a2 blur-tree: EXACTLY ONE stand-in mark, fill=light inactive token",
    "marks=%s" % [(e["fill"], e["rect"]) for e in m2], ok2)
add("A2b", "post a2 focused-after-blur: tree host owns focus",
    "focused=%s" % focused_key("post-a2"), focused_key("post-a2") == ["project-tree"])
p2 = mode(px("post-a2"), SELZONE)
add("A2c", "post a2 pixel dimmed zone mode = #c9e3ff (--bg-editor-selection-inactive light)",
    "mode=%s" % p2, p2 == "#c9e3ff")
p2p = mode(px("pre-a2"), SELZONE)
add("A2d", "pre a2 same arm: NO dim quad (bare canvas #f7f8f9) => feature delta",
    "mode=%s marks=%d" % (p2p, len(marks("pre-a2") or [])), p2p == "#f7f8f9" and len(marks("pre-a2") or []) == 0)

m3 = marks("post-a3")
ok3 = len(m3) == 1 and m3[0]["fill"] == "#1d3460ff"
add("A3a", "post a3 blur-tree dark: EXACTLY ONE stand-in mark, fill=dark inactive token",
    "marks=%s" % [(e["fill"], e["rect"]) for e in m3], ok3)
p3 = mode(px("post-a3"), SELZONE)
p3p = mode(px("pre-a3"), SELZONE)
add("A3b", "post a3 dark pixel mode = #1d3460 (--bg-editor-selection-inactive dark); pre bare #212326",
    "post=%s pre=%s" % (p3, p3p), p3 == "#1d3460" and p3p == "#212326")

# --- Item 2: find matches painted (b-series, fixed Enter script) ---
mb1 = marks("post-b1")
fills1 = Counter(e["fill"] for e in mb1)
mpre1 = Counter(e["fill"] for e in marks("pre-b1") or [])
plain_l = fills1.get("#fee6b1ff", 0)
cur_l = fills1.get("#fcd47eff", 0)
add("B1a", "post b1 light find 'value': plain match quads = #fee6b1 x>=1",
    "fills=%s" % dict(fills1), plain_l >= 1)
add("B1b", "post b1 light: current-match quad = #fcd47e x==1 (step-1 lane)",
    "current=%d" % cur_l, cur_l == 1)
add("B1c", "pre b1 same arm: ZERO search-match marks (the EDDIT #10 gap)",
    "fills=%s" % dict(mpre1), mpre1.get("#fee6b1ff", 0) == 0 and mpre1.get("#fcd47eff", 0) == 0)

mb2 = marks("post-b2")
fills2 = Counter(e["fill"] for e in mb2)
mpre2 = Counter(e["fill"] for e in marks("pre-b2") or [])
plain_d = fills2.get("#ba9752ff", 0)
cur_d = fills2.get("#f2c55cff", 0)
add("B2a", "post b2 dark find 'value': plain match quads = #ba9752 x>=1",
    "fills=%s" % dict(fills2), plain_d >= 1)
add("B2b", "post b2 dark: current-match quad = #f2c55c x==1",
    "current=%d" % cur_d, cur_d == 1)
add("B2c", "pre b2 same arm: ZERO search-match marks",
    "fills=%s" % dict(mpre2), mpre2.get("#ba9752ff", 0) == 0 and mpre2.get("#f2c55cff", 0) == 0)

# tri-lane coexistence: plain matches + the current lane + the Item1 inactive stand-in all
# paint in ONE frame while the find field holds focus (residual note #2: panel focus dims the
# stepped selection quad, exactly like cm keeps it at the inactive shade).
for pal, tag, plainhx, curhx, dimhx in (("light", "post-b1", "#fee6b1ff", "#fcd47eff", "#c9e3ffff"),
                                        ("dark", "post-b2", "#ba9752ff", "#f2c55cff", "#1d3460ff")):
    mm = Counter(e["fill"] for e in marks(tag))
    ok = mm.get(plainhx, 0) >= 1 and mm.get(curhx, 0) == 1 and mm.get(dimhx, 0) == 1
    add("B-%s" % pal[:1], "%s find frame: plain+current+inactive-stand-in tri-lane coexist" % pal,
        "plain=%d current=%d standin=%d" % (mm.get(plainhx, 0), mm.get(curhx, 0), mm.get(dimhx, 0)), ok)

# rc/tree gate over all 10 arms
alltags = ["pre-a1", "pre-a2", "pre-a3", "post-a1", "post-a2", "post-a3", "pre-b1", "pre-b2", "post-b1", "post-b2"]
rcs = {}
for tag in alltags:
    tp = os.path.join(OUT, tag + ".tree.json")
    pp = os.path.join(OUT, tag + ".png")
    rcs[tag] = os.path.exists(tp) and os.path.exists(pp)
add("G1", "all 10 arms produced tree.json + PNG (rc0 legs)", "complete=%d/10" % sum(rcs.values()), all(rcs.values()))
errs = []
for tag in alltags:
    ep = os.path.join(OUT, tag + ".err.txt")
    if os.path.exists(ep):
        t = open(ep, encoding="utf-8", errors="replace").read()
        if "unknown key" in t:
            errs.append(tag)
add("G2", "no arm stderr contains 'unknown key' (b-driver argv fix verified)", "offenders=%s" % errs, not errs)

nfail = sum(1 for r in R if r["verdict"] == "FAIL")
with open(os.path.join(OUT, "results.json"), "w", encoding="utf-8") as f:
    json.dump({"checks": len(R), "fail": nfail, "rows": R}, f, indent=1, ensure_ascii=False)
print("== checks=%d FAIL=%d ==" % (len(R), nfail))
