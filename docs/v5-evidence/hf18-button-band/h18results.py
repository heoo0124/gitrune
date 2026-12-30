# hf18 final results builder — before/after rect table, KEEP regression, compact (B3) symmetry.
# Flights: c1/c1b commit panel; c3/c3b new-branch card; d2/d2b about; d4/d4b settings(+proxy KEEP);
# d5d/d5db find-bar KEEP; d6/d6b compact about; d7/d7b pull dialog.
import json, os

OUT = os.path.join(os.environ["TEMP"], "v5h18", "live")
CHECKS = []


def keys(tag):
    p = os.path.join(OUT, tag + ".tree.json")
    if not os.path.exists(p):
        return None
    d = json.load(open(p, encoding="utf-8-sig"))
    ks = {}
    st = list(d.get("elements") or [])
    while st:
        x = st.pop()
        k = x.get("key")
        if k and k not in ks:
            ks[k] = tuple(x["rect"])
        st.extend(x.get("children") or [])
    return ks


def add(name, ok, actual, expect, note):
    CHECKS.append({"check": name, "pass": bool(ok), "actual": actual, "expect": expect, "note": note})


c1, c1b = keys("c1"), keys("c1b")
c3, c3b = keys("c3"), keys("c3b")
d2, d2b = keys("d2"), keys("d2b")
d4, d4b = keys("d4"), keys("d4b")
d5d, d5db = keys("d5d"), keys("d5db")
d6, d6b = keys("d6"), keys("d6b")
d7, d7b = keys("d7"), keys("d7b")

# ---------- CONVERT lane: dialog/primary 24 -> 28 ----------
conv = [
    ("commit-button", c1, c1b, "commit panel primary (AUDIT r0b row)"),
    ("commit-push-button", c1, c1b, "commit panel primary"),
    ("about-ok", d2, d2b, "About dialog footer (Dialog.tsx:81)"),
    ("new-branch-create", c3, c3b, "New Branch card footer"),
    ("new-branch-cancel", c3, c3b, "New Branch card footer"),
    ("settings-ok", d4, d4b, "Settings card footer"),
    ("settings-cancel", d4, d4b, "Settings card footer"),
    ("settings-apply", d4, d4b, "Settings card footer"),
    ("pull-ok", d7, d7b, "Pull dialog footer"),
    ("pull-cancel", d7, d7b, "Pull dialog footer"),
]
for key, da, db, why in conv:
    ra = da.get(key) if da else None
    rb = db.get(key) if db else None
    add("convert__" + key, ra and rb and ra[3] == 28.0 and rb[3] == 24.0,
        {"after": list(ra) if ra else None, "before": list(rb) if rb else None},
        "after h=28.0, before h=24.0", why)
    if ra and rb:
        if key == "commit-push-button":
            # Honest reprice: this button carries .shrink().min_w(0) — the
            # .pushButton { flex: 0 1 auto; min-width: 0 } truncation lane (CommitView.module.css:
            # 166-169, comment at commit.rs:2535): the +4 padding is absorbed by label shrink, so
            # width is NOT pinned +4. What must hold: height 24->28 and the row's right edge is
            # conserved (the neighbouring primary takes its +4, push gives some back).
            r_end_a = ra[0] + ra[2]
            r_end_b = rb[0] + rb[2]
            add("pad_width__" + key, abs(r_end_a - r_end_b) <= 2.0,
                {"after_right_edge": round(r_end_a, 2), "before_right_edge": round(r_end_b, 2)},
                "flex-shrink lane: row right edge conserved ±2 (NOT a +4 pad claim)",
                "documented truncation (min_w 0); h assert above carries the band proof")
        else:
            add("pad_width__" + key, round(ra[2] - rb[2], 2) == 4.0,
                {"after_w": ra[2], "before_w": rb[2], "delta": round(ra[2] - rb[2], 2)},
                "w +4 (Large padding_x 14 vs Regular 12)", "kit metrics.rs:82-83")

# ---------- card height cascade (documented) ----------
ca, cb = c3.get("new-branch-card"), c3b.get("new-branch-card")
add("card__new_branch_grows", ca and cb and round(ca[3] - cb[3], 2) == 4.0,
    {"after": list(ca), "before": list(cb)}, "card h +4 (footer band, content-driven)", "cascade")
aa, ab = d2.get("about-card"), d2b.get("about-card")
add("card__about_grows", aa and ab and round(aa[3] - ab[3], 2) == 4.0,
    {"after": list(aa), "before": list(ab)}, "about card +4", "cascade")
pa, pb = d7.get("pull-dialog"), d7b.get("pull-dialog")
add("card__pull_grows", pa and pb and round(pa[3] - pb[3], 2) == 4.0,
    {"after": list(pa), "before": list(pb)}, "pull dialog +4", "cascade")
add("card__settings_fixed_980x720", d4.get("settings-card") == d4b.get("settings-card")
    and d4["settings-card"][2] == 980.0 and d4["settings-card"][3] == 720.0,
    {"after": list(d4.get("settings-card")), "before": list(d4b.get("settings-card"))},
    "settings card box unchanged (fixed 980x720)", "no card resize")

# ---------- KEEP lane: toolbars / inline strips / status widgets IDENTICAL ----------
for key in ["main-menu-button", "stripe-button-commit", "stripe-button-git", "title-bar"]:
    add("keep__" + key, c1.get(key) == c1b.get(key) and c1.get(key) is not None,
        {"after": list(c1.get(key)) if c1.get(key) else None,
         "before": list(c1b.get(key)) if c1b.get(key) else None},
        "rect byte-identical before/after", "toolbar/stripe regression lane")

# find-bar Replace lives inside .h(24) strip — MUST stay 24 and identical (ruling overflow flag)
for key in ["find-replace-one", "find-replace-all"]:
    ra, rb = d5d.get(key), d5db.get(key)
    add("keep__" + key, ra and rb and ra == rb and ra[3] == 24.0,
        {"after": list(ra) if ra else None, "before": list(rb) if rb else None},
        "stays 24 AND identical (ref FindBar.tsx size=small; .h(24) host)", "overflow-host flag")
add("keep__find-bar_whole", d5d is not None and d5db is not None and d5d == d5db,
    {"n_keys": len(d5d or {}), "identical": d5d == d5db},
    "entire find-bar key set byte-identical across binaries", "strongest KEEP proof")

# settings KEEP page button (proxy Check connection = ref httpProxy.tsx:225 size=small)
k_a, k_b = d4.get("set-proxy-check"), d4b.get("set-proxy-check")
add("keep__set-proxy-check", k_a and k_b and k_a == k_b and k_a[3] == 24.0,
    {"after": list(k_a) if k_a else None, "before": list(k_b) if k_b else None},
    "page button stays 24 identical", "settings KEEP lane")

# ---------- compact (B3) three-lane symmetry ----------
ra, rb = d6.get("about-ok"), d6b.get("about-ok")
add("compact__about_collapses_24", ra and ra[3] == 24.0,
    {"after_compact": list(ra) if ra else None, "after_normal": list(d2.get("about-ok")),
     "before_compact": list(rb) if rb else None},
    "compact dialog button = 24 (tokens.css:1461)", "B3 via helper size lane")
add("symmetry__28_normal_24_compact", d2["about-ok"][3] == 28.0 and ra and ra[3] == 24.0,
    {"normal_h": d2["about-ok"][3], "compact_h": ra[3] if ra else None},
    "same binary: 28 normal / 24 compact", "three-lane split honest")

# ---------- BarButton status lane already exact (22) — untouched ----------
sb = c1.get("stripe-button-commit")
add("keep__stripe_button_30", sb and sb == c1b.get("stripe-button-commit"),
    {"after": list(sb), "before": list(c1b.get("stripe-button-commit"))},
    "stripe IconButton lane untouched (30)", "IconButton not a Button")

p = sum(1 for c in CHECKS if c["pass"])
res = {"wave": "hf18-button-band-B", "exe_after_sha": "588843774A0A4D006EADFB1B6F32D0FF4F205BD99267B6DB87877071F498EE4C",
       "exe_before_sha": "EF0A718389EDBDC63C42CA5EC08DAE2FD3F19DC54077098FEF5EBCC364FD7A85",
       "mechanism": "theme::dialog_button -> Button::control_size(Large), compact->Regular",
       "checks": CHECKS, "passed": p, "failed": len(CHECKS) - p}
json.dump(res, open(os.path.join(OUT, "results.json"), "w", encoding="utf-8"), indent=1)
print("checks=%d pass=%d FAIL=%d" % (len(CHECKS), p, len(CHECKS) - p))
for c in CHECKS:
    print(("PASS" if c["pass"] else "FAIL"), c["check"])
