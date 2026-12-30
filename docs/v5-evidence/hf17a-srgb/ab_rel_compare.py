# Append RELEASE-arm A/B checks (rpre/rpost) to %TEMP%\v5h17a\results.json.
# Same expectation law as debug; the caption red rows come from PNG pixels.
import io, json, os
from PIL import Image

A = os.path.join(os.environ["TEMP"], "v5h17a", "ab")
RP = os.path.join(os.environ["TEMP"], "v5h17a", "results.json")


def load(v, tag):
    d = json.load(io.open(os.path.join(A, v, tag + ".tree.json"), encoding="utf-8"))
    im = Image.open(os.path.join(A, v, tag + ".png")).convert("RGB")
    return d, im


def bykey(d, key):
    for e in d["elements"]:
        if e.get("key") == key:
            return e
    return None


def px(im, x, y):
    sx = im.width / 1440.0
    return "#%02x%02x%02x" % im.load()[int(x * sx), int(y * sx)]


def dsum(a, b):
    a, b = a.lstrip("#"), b.lstrip("#")
    return sum(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) for i in (0, 2, 4))


res = json.load(io.open(RP, encoding="utf-8"))
new = []


def add(name, ok, pre, post, expre, exppost, note):
    new.append({"check": name, "pass": bool(ok), "pre": pre, "post": post,
                "expected_pre": expre, "expected_post": exppost, "note": note})
    print("%-4s %-40s pre=%s post=%s" % ("PASS" if ok else "FAIL", name, pre, post), flush=True)


dp, _ = load("rpre", "a_dark")
dq, _ = load("rpost", "a_dark")
add("REL_tree_selected_dark",
    bykey(dp, "log-row-1")["fill"] == "#718cb2ff" and bykey(dq, "log-row-1")["fill"] == "#2a4371ff",
    bykey(dp, "log-row-1")["fill"], bykey(dq, "log-row-1")["fill"],
    "#718cb2ff", "#2a4371ff", "release arm (lesson 4-15): debug law reproduces on release")
add("REL_tab_pill_dark",
    bykey(dp, "git-tab-log")["fill"] == "#687e9fff" and bykey(dq, "git-tab-log")["fill"] == "#233558ff",
    bykey(dp, "git-tab-log")["fill"], bykey(dq, "git-tab-log")["fill"],
    "#687e9fff", "#233558ff", "release arm")
dl, _ = load("rpre", "a_light")
dlq, _ = load("rpost", "a_light")
add("REL_tree_selected_light",
    bykey(dl, "log-row-1")["fill"] == "#e9f0ffff" and bykey(dlq, "log-row-1")["fill"] == "#d0dffeff",
    bykey(dl, "log-row-1")["fill"], bykey(dlq, "log-row-1")["fill"],
    "#e9f0ffff", "#d0dffeff", "release arm (h16 acceptance lane on release)")
add("REL_frame_bg_frame_dark",
    bykey(dp, "workbench-root")["fill"] == "#6c6e73ff" and bykey(dq, "workbench-root")["fill"] == "#26282cff",
    bykey(dp, "workbench-root")["fill"], bykey(dq, "workbench-root")["fill"],
    "#6c6e73ff", "#26282cff", "release arm")
dc, imc = load("rpre", "c_light")
dcq, imcq = load("rpost", "c_light")
e0, e1 = bykey(dc, "title-bar-close"), bykey(dcq, "title-bar-close")
p0 = px(imc, e0["rect"][0] + 8, e0["rect"][1] + e0["rect"][3] / 2)
p1 = px(imcq, e1["rect"][0] + 8, e1["rect"][1] + e1["rect"][3] / 2)
add("REL_caption_hover_pixel", dsum(p0, "#e3725d") <= 8 and dsum(p1, "#c42b1c") <= 8, p0, p1,
    "~#e3725d", "~#c42b1c", "release arm PNG lane: caption red converges on spec")
add("REL_overlay_stripe_identical",
    bykey(dp, "stripe-button-project")["fill"] == bykey(dq, "stripe-button-project")["fill"] == "#ffffff29",
    "#ffffff29", "#ffffff29", "byte-identical", "byte-identical", "release arm alpha immunity")

res["results"].extend(new)
res["release"] = {
    "pre_exe": "%TEMP%\\v5h17a\\before-release.exe (canonical 12:58:27, sha 08DC263D...A466D8)",
    "post_exe": "E:\\rust-target\\release\\gitrune-desktop.exe (2026-12-30 14:26:37, GITRUNE_VERSION=0.5.0-alpha1, build-release.txt)",
    "note": "v5-lessons 4-15: async/UI regressions re-run on release; headless --script uses virtual clock, --fps 240 applied",
}
res["checks"] = len(res["results"])
res["failed"] = sum(1 for c in res["results"] if not c["pass"])
json.dump(res, io.open(RP, "w", encoding="utf-8"), indent=1)
print("TOTAL checks=%d FAIL=%d" % (res["checks"], res["failed"]), flush=True)
