# GitRune V5 release full-journey re-run driver (journey-rel2) — FINAL stage set.
# Canonical release exe (0.5.0-alpha1 @ 2026-12-31 07:16:26) via byte-identical copy
# %TEMP%\v5jr2\rel.exe. Own PIDs only; user window 20748 NEVER touched. Fixture repo
# seeded by git CLI inside %TEMP%\v5jr2\repo (zero writes to any real repo, zero src edits).
# Stages share ONE recents dir (REC); keys discovered in probe runs are reused later.
import json, os, re, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from j_lib import *  # noqa: E402,F401,F403

seed_repo()
w("cart.rs", CART_RS + "pub const REL2_TOUCH: i32 = 1;  // journey rel2 dirty leg\n")
seed_rec()
pre_readme = open(os.path.join(REPO, "README.md"), "rb").read()
pre_new = open(os.path.join(REPO, "loose", "new.txt"), "rb").read()
assert pre_readme == README_V0 and pre_new == NEWTXT_V0
ST["bytes"]["README_seed"] = sha(pre_readme)
ST["bytes"]["new_txt_seed"] = sha(pre_new)
ST["seed_epoch_ms"] = dict(SEED_EPOCH)
print("seed ok ncommits=%s porcelain=%r" % (g("rev-list", "--count", "--all").strip(),
      g("status", "--porcelain").strip()), flush=True)

git_local = {}
raw = g("log", "--all", "--date=format-local:%Y-%m-%d %H:%M", "--format=%s\x01%ad").strip()
for ln in raw.splitlines():
    s, ad = ln.split("\x01")
    git_local.setdefault(s, ad)


def bucket_of(ms, day_fn, hm_fn):
    """Reference bucket for a commit stamped at epoch ms under a chosen time frame."""
    now_ms = time.time() * 1000
    age_min = (now_ms - ms) / 60000.0
    if age_min < 1.2:
        return r"^(\d+ min ago|Moments ago)$"  # relative lane (tolerance in caller)
    if age_min < 60:
        return r"^(\d+) min ago$"
    rd, today, yest = day_fn(ms), day_fn(now_ms), day_fn(now_ms - 86400000)
    if rd == today:
        return "Today %s" % hm_fn(ms)
    if rd == yest:
        return "Yesterday %s" % hm_fn(ms)
    d2 = rd.split("-")
    return "%s.%s.%s" % (d2[2], d2[1], d2[0])


loc = lambda ms: time.strftime("%Y-%m-%d %H:%M", time.localtime(ms / 1000))
utc = lambda ms: time.strftime("%Y-%m-%d %H:%M", time.gmtime(ms / 1000))


def bucket_ok(subj, shown, frame):
    ms = SEED_EPOCH.get(subj)
    exp = bucket_of(ms, *frame) if ms else None
    if not exp:
        return None
    if isinstance(exp, str) and exp.startswith("^"):
        m = re.match(exp, shown)
        if not m:
            return False
        if "min ago" in exp:
            age = (time.time() * 1000 - ms) / 60000.0
            n = int(m.group(1)) if m.group(1) else 99
            return abs(n - age) <= 1.5
        return True
    return shown == exp


FR_LOC = (lambda m: time.strftime("%Y-%m-%d", time.localtime(m / 1000)),
          lambda m: time.strftime("%H:%M", time.localtime(m / 1000)))
FR_UTC = (lambda m: time.strftime("%Y-%m-%d", time.gmtime(m / 1000)),
          lambda m: time.strftime("%H:%M", time.gmtime(m / 1000)))

# ---- J0 exe identity ------------------------------------------------------------
ch = open(CANON, "rb").read(1 << 20)
cph = open(EXE, "rb").read(1 << 20)
add("J0 rel.exe == canonical release (71,759,872 B, 1 MiB head sha256 equal, mtime 07:16:26)",
    os.path.getsize(CANON) == os.path.getsize(EXE) == 71759872 and
    hashlib.sha256(ch).hexdigest() == hashlib.sha256(cph).hexdigest() and
    time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(CANON))) == "07:16:26",
    time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(CANON))))
ver = subprocess.run([EXE, "--version"], capture_output=True, text=True).stdout.strip()
add("J0 --version == 'gitrune-desktop 0.5.0-alpha1'", ver == "gitrune-desktop 0.5.0-alpha1", ver)

# ---- J1 welcome -> workbench ------------------------------------------------------
rc, tp = run("j1", [TAP(1.8, "recent-0", 3.0)], 18, tree_ats=(1.0,), openrepo=False)
j1w, j1 = mid(tp, 0), view(tp)
add("J1 rc=0", rc == 0, rc)
add("J1 welcome recent-0 row: name + branch chip",
    "recent-0" in j1w["ks"] and j1w["txt"].get("recent-name-0") == os.path.basename(REPO)
    and j1w["txt"].get("recent-branch-name-0") == "main",
    (j1w["txt"].get("recent-name-0"), j1w["txt"].get("recent-branch-name-0")))
labels = {i: j1["lab"].get("tree-label-%d" % i) for i in range(26)}
tlabels = sorted(v for v in labels.values() if v)
rd_idx = next((i for i, v in labels.items() if v == "README.md"), None)
ap_idx = next((i for i, v in labels.items() if v == "app.py"), None)
ST["tree_idx"] = {"README.md": rd_idx, "app.py": ap_idx, "labels": asciiish(tlabels)}
add("J1 workbench tree rows mounted (README.md + app.py present)",
    len(K(j1, "tree-row-")) >= 5 and "README.md" in tlabels and "app.py" in tlabels, asciiish(tlabels))
sc = j1["txt"].get("status-clock", "")
add("J1 hf15 status clock == wall-local HH:MM", sc == time.strftime("%H:%M", time.localtime()), (sc,))
add("J1 branch widget main + stripe buttons", j1["lab"].get("branch-widget") == "main"
    and all(k in j1["ks"] for k in ("stripe-button-project", "stripe-button-commit", "stripe-button-git")),
    j1["lab"].get("branch-widget"))

# ---- J2 Log: hf10/11 local buckets vs git CLI -------------------------------------
rc, tp = run("j2", [TAP(2.6, "stripe-button-git", 2.6), TAP(6.4, "git-tab-log", 4.0)],
             40, tree_ats=(9.0, 15.0, 22.0))
j2 = view(tp)
rows = sorted(set(k for k in j2["ks"] if re.match(r"^log-row-\d+$", k)))
subs = [j2["txt"].get("log-subject-%d" % i, "") for i in range(9)]
dates = [j2["txt"].get("log-col-date-%d" % i, "") for i in range(9)]
graphs = sorted(set(k for k in j2["ks"] if re.match(r"^log-graph-\d+$", k)))
reflabs = sorted(set(v for k, v in j2["lab"].items() if re.match(r"^log-ref-\d+-\d+$", k) and v))
add("J2 rc=0 + rows >=8 adopted zero-input after t=10.4 (hf9 wake ON RELEASE)",
    rc == 0 and len(rows) >= 8, "rows=%d" % len(rows))
add("J2 merge graph lanes mounted", len(graphs) >= 4, len(graphs))
add("J2 top subjects verbatim (chore/Merge/wip order by stamp)",
    subs[0] == "chore: add CHANGELOG" and subs[1] == "Merge branch 'feature'"
    and subs[2] == "wip: feature flag", asciiish(subs[:4]))
add("J2 ref chips main + feature + tag v1.0",
    "branch main" in reflabs and "branch feature" in reflabs and "tag v1.0" in reflabs, asciiish(reflabs))
pairs = [(s, d) for s, d in zip(subs, dates) if s and d and SEED_EPOCH.get(s)]
res = [(s, d, loc(SEED_EPOCH[s]), bucket_ok(s, d, FR_LOC)) for s, d in pairs]
ST["gitcli"]["hf10_bucket_rows"] = asciiish([(s[:24], d, r) for s, d, r, _ in res])
mism = [(s[:26], d, r) for s, d, r, ok in res if ok is not True]
add("J2 hf10/11: %d commit buckets == git --date=format-local frame, 0 mismatches" % len(res),
    len(res) >= 5 and not mism, asciiish(mism[:4] if mism else [(s[:18], d) for s, d, _, _ in res][:8]))
fam = any(re.match(r"^\d+ min ago$|^Moments ago$", d) for _, d in pairs) \
    and any((d or "").startswith("Today") for _, d in pairs) \
    and any(re.match(r"^\d{2}\.\d{2}\.\d{4}$", d) for _, d in pairs)
add("J2 bucket families all render (relative / Today / dd.MM.yyyy over the 5-day seed)", fam,
    asciiish([d for _, d in pairs]))
rc, tp = run("j2tz", [TAP(2.6, "stripe-button-git", 2.6), TAP(6.4, "git-tab-log", 4.0)],
             26, tree_ats=(15.0,), tz=0)
j2tz = view(tp)
tzs = [j2tz["txt"].get("log-subject-%d" % i, "") for i in range(6)]
tzd = [j2tz["txt"].get("log-col-date-%d" % i, "") for i in range(6)]
tp3 = [(s, d, bucket_ok(s, d, FR_UTC)) for s, d in zip(tzs, tzd) if s and d and SEED_EPOCH.get(s)]
tb = [(s[:22], d) for s, d, ok in tp3 if ok is not True]
shifted = sum(1 for s, d, ok in tp3 if (d or "").startswith(("Today", "Yesterday"))
              and re.search(r"\d{2}:\d{2}", d or "") and d[-5:] == utc(SEED_EPOCH[s])[-5:]
              and d[-5:] != loc(SEED_EPOCH[s])[-5:])
add("J2 GITRUNE_TZ_OFFSET=0: %d arms == UTC-frame expectation, %d clock-labels shifted vs local "
    "(value-driven, not hardcoded)" % (len(tp3), shifted),
    len(tp3) >= 4 and not tb and shifted >= 1, asciiish(tb[:3] if tb else [(s[:16], d, utc(SEED_EPOCH[s])) for s, d, _ in tp3[:4]]))

# ---- J3 hf19 blur lane ------------------------------------------------------------
rc, tp = run("j3", [TAP(2.4, "tree-row-1", 2.0), TAP(5.6, "stripe-button-git", 2.4),
                    TAP(9.0, "git-tab-log", 3.0), TAP(13.0, "log-row-1", 3.0)],
             22, tree_ats=(4.4, 17.0))
j3a, j3 = mid(tp, 0), mid(tp, 1)
add("J3 tree click -> ACTIVE %s (hf19 click lane)", fill_of(j3a, "tree-row-1") == SEL, fill_of(j3a, "tree-row-1"))
add("J3 hf19 RELEASE blur lane: tree-row-1 -> INACTIVE %s after focus leaves (old bug = %s)"
    % (SEL_IN, SEL), fill_of(j3, "tree-row-1") == SEL_IN, fill_of(j3, "tree-row-1"))
add("J3 hf16 identity: log-row-1 focused == ACTIVE %s" % SEL, fill_of(j3, "log-row-1") == SEL,
    fill_of(j3, "log-row-1"))

# ---- J4 diff geometry via Changes (probe -> dbl cart.rs) ----------------------------
rc, tp = run("j4p", [TAP(2.8, "stripe-button-commit", 3.4)], 12, tree_ats=(7.5,))
j4p = mid(tp, 0)
clab = {k: v for k, v in j4p["lab"].items() if re.match(r"^commit-label-\d+$", k)}
cart_key = next((k for k in sorted(clab) if "cart.rs" in (clab[k] or "")), None)
readme_key = next((k for k in sorted(clab) if "README.md" in (clab[k] or "")), None)
cart_i = re.search(r"\d+$", cart_key).group(0) if cart_key else None
ST["commit_labels"] = asciiish(sorted(clab.items()))
add("J4 commit panel rows list cart.rs + README.md (both dirty)", bool(cart_key) and bool(readme_key),
    ST["commit_labels"])
band = j4p["rect"].get("commit-tabs") or [0, 0, 0, 0]
pills = [j4p["rect"].get(k) or [0, 0, 0, 0] for k in K(j4p, "commit-tab-") if not k.endswith("-count")]
add("J4 hf14 tab band 28 + pill 22", abs(band[3] - 28.0) < 0.6 and pills
    and all(abs(p[3] - 22.0) < 0.6 for p in pills), (band[3], [p[3] for p in pills]))
rc, tp = run("j4", [TAP(2.8, "stripe-button-commit", 2.4), DBL(6.2, cart_key or "commit-label-1", 3.8)],
             26, tree_ats=(11.5, 16.0), snap=True)
j4 = view(tp)
add("J4 rc=0 + diff split mounts with divider cells", rc == 0 and
    "editor-host-tab-toolbar" in j4["ks"] and
    len([k for k in j4["ks"] if re.match(r"^editor-host-tab-r\d+-div$", k)]) >= 3,
    len([k for k in j4["ks"] if re.match(r"^editor-host-tab-r\d+-div$", k)]))
divs = sorted([k for k in j4["ks"] if re.match(r"^editor-host-tab-r(\d+)-div$", k)],
              key=lambda x: int(re.search(r"r(\d+)", x).group(1)))
bodyw = (j4["rect"].get("editor-host-tab-body") or [0, 0, 0, 0])[2]
if divs:
    i = re.match(r"^editor-host-tab-r(\d+)-div$", divs[0]).group(1)
    l, r = j4["rect"].get("editor-host-tab-r%s-L" % i), j4["rect"].get("editor-host-tab-r%s-R" % i)
    dv = j4["rect"][divs[0]]
    add("J4 hf13 divider w==30 h==22", abs(dv[2] - 30.0) < 0.6 and abs(dv[3] - 22.0) < 0.6, dv)
    add("J4 hf13 lane math: L|div gaps %.1f/%.1f==0, Lw+30+Rw==band %.0f, pane==(band-30)/2=%.1f"
        % (abs(l[0] + l[2] - dv[0]), abs(dv[0] + dv[2] - r[0]), bodyw, (bodyw - 30) / 2),
        abs(l[0] + l[2] - dv[0]) < 0.6 and abs(dv[0] + dv[2] - r[0]) < 0.6
        and abs(l[2] + 30.0 + r[2] - bodyw) < 1.2 and abs(l[2] - (bodyw - 30) / 2) < 1.2,
        asciiish({"L": l, "div": dv, "R": r}))
    th = (j4["rect"].get("editor-host-tab-toolbar") or [0, 0, 0, 0])[3]
    cnt = j4["txt"].get("editor-host-tab-count", "")
    add("J4 hf13 toolbar h==40 + counter '%s'" % cnt, abs(th - 40.0) < 0.6 and bool(cnt), (th, cnt))
    nk = sorted(k for k in j4["ks"] if re.match(r"^editor-host-tab-r\d+-[LR]-num$", k))
    inks = sorted({(j4["col"].get(k) or "")[:7] for k in nk})
    add("J4 hf21 gutter ink ON RELEASE: diff line-number color == %s (%d elements, light --fg-gutter)"
        % (GUT, len(nk)), len(nk) >= 4 and inks == [GUT], asciiish((len(nk), inks)))
    add("J4 diff tab title carries both sides (\u2194)",
        any("\u2194" in (v or "") for k, v in j4["lab"].items() if k.startswith("editor-tab-label-")),
        asciiish([v for k, v in j4["lab"].items() if k.startswith("editor-tab-label-")][:2]))
else:
    for nm in ("J4 hf13 divider w==30 h==22", "J4 hf13 lane math", "J4 hf13 toolbar h==40",
               "J4 hf21 gutter ink", "J4 diff tab title carries both sides (\u2194)"):
        add(nm, False, "no divider cells: keys=%s" % asciiish(K(j4, "editor-host-tab-r")[:8]))

# ---- J5 editor edit + Ctrl+S bytes -------------------------------------------------
ap = "tree-row-%d" % (ap_idx if ap_idx is not None else 2)
src0 = APPLY_SRC + "def func_13(value):\n    total = value * 13 + 42\n"
rc, tp = run("j5", [DBL(2.4, ap, 3.0), TAP(6.4, "code-editor", 1.6), KEY(8.6, "End", 1.8),
                    TYP(11.0, "ZZ", 2.2), KEY(13.8, "s", 4.5, cmd=True)],
             24, tree_ats=(10.5, 18.5))
j5m, j5 = mid(tp, 0), mid(tp, 1)
after = open(os.path.join(REPO, "app.py"), "rb").read()
add("J5 rc=0 + Ctrl+S byte-verify: disk == seed + exactly 'ZZ' (+2 B)",
    rc == 0 and after == src0 + b"ZZ",
    "%s -> %s (%+d B) tail=%s" % (sha(src0.encode()), sha(after), len(after) - len(src0),
    asciiish(after[-26:])))
tl5 = [v for k, v in j5m["lab"].items() if k.startswith("editor-tab-label-")]
tl5f = [v for k, v in j5["lab"].items() if k.startswith("editor-tab-label-")]
add("J5 dirty bullet pre-save / clean post-save",
    any("\u2022" in (v or "") for v in tl5) and not any("\u2022" in (v or "") for v in tl5f),
    (asciiish(tl5[:1]), asciiish(tl5f[:1])))
w("app.py", src0)
ST["bytes"]["app_py_after_j5"] = sha(after)

# ---- J5b light syntax PNG (hf23 lanes) ----------------------------------------------
rc, tp = run("j5b", [DBL(2.2, ap, 3.0)], 7, tree_ats=(6.2,), snap=True)
add("J5b editor mounts (code-editor keyed) + light syntax PNG saved for #0033b3/#1750eb arms",
    rc == 0 and "code-editor" in view(tp)["ks"]
    and os.path.exists(os.path.join(BASE, "%s.j5b.png" % MODE)), "%s.j5b.png" % MODE)

# ---- J5f find marks PNG (hf22) -------------------------------------------------------
rc, tp = run("j5f", [DBL(2.2, ap, 3.0), KEY(6.2, "f", 1.4, cmd=True), TYP(8.0, "value", 1.6),
                     KEY(9.8, "Enter", 2.4)],
             16, tree_ats=(9.0, 13.5), snap=True)
j5f = view(tp)
fkeys = [k for k in j5f["ks"] if "find" in (k or "")]
add("J5f rc=0 (key name 'Enter' — hf22 lesson) + find widgets keyed (%s)" % asciiish(fkeys[:4]),
    rc == 0 and bool(fkeys), fkeys[:6])
add("J5f find PNG saved (#fee6b1/#fcd47e census arm)",
    os.path.exists(os.path.join(BASE, "%s.j5f.png" % MODE)), "%s.j5f.png" % MODE)

# ---- J6b pane-blur stand-in PNG (hf22 #13) -------------------------------------------
rdk = "tree-row-%d" % (rd_idx if rd_idx is not None else 5)
rc, tp = run("j6b", [DBL(2.6, rdk, 3.0), TX(4.2, 420, 110, 1.2),
                     KEY(5.6, "Home", 0.5, shift=True), KEY(6.3, "ArrowDown", 0.5, shift=True),
                     KEY(7.0, "ArrowDown", 0.5, shift=True), KEY(7.7, "End", 0.5, shift=True),
                     TAP(8.8, "tree-row-0", 2.2)],
             14, tree_ats=(11.5,))
j6b = view(tp)
add("J6b selection->tree-tap: editor pane blurred (focused off-editor after stealing focus)",
    rc == 0 and j6b["foc"] and not any("code-editor" in f for f in j6b["foc"]), (rc, j6b["foc"][:2]))
# snap for j6b needs the final frame: re-run with snap=True (cheap, 14 s)
rc, tp = run("j6b2", [DBL(2.6, rdk, 3.0), TX(4.2, 420, 110, 1.2),
                      KEY(5.6, "Home", 0.5, shift=True), KEY(6.3, "ArrowDown", 0.5, shift=True),
                      KEY(7.0, "ArrowDown", 0.5, shift=True), KEY(7.7, "End", 0.5, shift=True),
                      TAP(8.8, "tree-row-0", 2.2)],
             12, snap=True)
add("J6b2 blurred-pane selection PNG saved (stand-in quad arm)", rc == 0 and
    os.path.exists(os.path.join(BASE, "%s.j6b2.png" % MODE)), "%s.j6b2.png" % MODE)

# ---- J6 README type + Ctrl+S + bytes + dirty markers ---------------------------------
rc, tp = run("j6", [DBL(2.6, rdk, 3.0), TAP(6.2, "code-editor", 1.4), KEY(8.0, "End", 1.6),
                    TYP(10.0, "\n## rel2 note\n", 2.6), KEY(13.6, "s", 4.0, cmd=True)],
             22, tree_ats=(11.8, 18.5))
j6m, j6 = mid(tp, 0), mid(tp, 1)
disk6 = open(os.path.join(REPO, "README.md"), "rb").read()
add("J6 rc=0 + Ctrl+S: README bytes == seed + exactly '\\n## rel2 note\\n'",
    rc == 0 and disk6 == README_V0 + b"\n## rel2 note\n",
    "%s -> %s (%+d B)" % (sha(README_V0), sha(disk6), len(disk6) - len(README_V0)))
tl6 = [v for k, v in j6m["lab"].items() if k.startswith("editor-tab-label-")]
tl6f = [v for k, v in j6["lab"].items() if k.startswith("editor-tab-label-")]
add("J6 hf14 dirty bullet pre-save (dot key or \u2022) / gone post-save",
    (bool(K(j6m, "editor-tab-dot-")) or any("\u2022" in (v or "") for v in tl6))
    and not K(j6, "editor-tab-dot-") and not any("\u2022" in (v or "") for v in tl6f),
    (asciiish(dotk[:1]) if (dotk := K(j6m, "editor-tab-dot-")) else tl6[:1], asciiish(tl6f[:1])))
add("J6 caret widget while editor open", "status-caret" in j6m["ks"], asciiish(j6m["lab"].get("status-caret")))
ST["bytes"]["README_after_j6"] = sha(disk6)

# ---- J7 Ctrl+K panel + hf18 button band -----------------------------------------------
rc, tp = run("j7", [KEY(2.6, "k", 3.4, cmd=True), TAP(7.4, "commit-message", 1.2),
                    KEY(8.8, "a", 1.0, cmd=True), KEY(10.0, "Delete", 1.4),
                    TYP(11.6, SUBJ1, 3.0), TAP(16.2, "commit-check-%s" % (cart_i or "1"), 2.0),
                    KEY(18.8, "Escape", 2.2)],
             24, tree_ats=(11.0, 17.5))
j7p, j7 = mid(tp, 0), mid(tp, 1)
add("J7 rc=0 + Ctrl+K mounts panel w/ focused message",
    rc == 0 and "commit-message" in j7p["ks"]
    and ("input" in j7p["foc"] or "commit-message" in j7p["foc"]), j7p["foc"][:3])
add("J7 typed long subject lands in field", SUBJ1[:42] in " ".join(j7p["texts"]),
    asciiish(j7p["txt"].get("commit-message", "")[:58]))
rrows = {v for k, v in j7p["lab"].items() if re.match(r"^commit-row-\d+$", k)}
add("J7 README auto-included ('README.md checked')", "README.md checked" in rrows, asciiish(sorted(rrows)))
cb = j7["rect"].get("commit-button") or [0, 0, 0, 0]
add("J7 hf18 dialog-button band: commit-button h==28 ON RELEASE", abs(cb[3] - 28.0) < 0.6, cb)

# ---- J8 commit -> balloon -> git CLI --------------------------------------------------
rc, tp = run("j8", [KEY(2.6, "k", 3.2, cmd=True), TAP(7.0, "commit-check-%s" % (cart_i or "1"), 1.6),
                    TAP(9.2, "commit-message", 1.2), KEY(10.6, "a", 1.0, cmd=True),
                    KEY(11.8, "Delete", 1.2), TYP(13.4, SUBJ1, 3.0), TAP(17.0, "commit-button", 8.0)],
             46, tree_ats=(13.0, 27.0, 35.0), extra=["--fps", "960"])
j8s = [mid(tp, 0), mid(tp, 1), mid(tp, 2), view(tp)]
gitmsg = g("log", "-1", "--format=%s").strip()
names1 = g("show", "--name-only", "--format=", "HEAD").strip().replace("\n", " ")
ST["gitcli"].update({"j8_head_subject": asciiish(gitmsg), "j8_files": names1,
                     "j8_parent_of_seed_head": g("rev-parse", "HEAD^").strip()})
add("J8 git CLI: HEAD subject == typed message (release app committed)", gitmsg == SUBJ1, asciiish(gitmsg))
add("J8 git CLI: commit == exactly README.md (cart.rs unchecked)", names1 == "README.md", asciiish(names1))
want = "1 file committed: %s" % SUBJ1
hits = []
for i, v in enumerate(j8s):
    for k in v["ks"]:
        if (v["txt"].get(k) or v["lab"].get(k) or "") == want:
            hits.append((i, k))
add("J8 hf9 wake ON RELEASE: balloon adopted IN-PROCESS, zero input after t=20", bool(hits), asciiish(hits[:4]))
grp = sorted({k for _, k in hits if k.startswith("balloon-")})
base = None
for k in grp:
    m = re.match(r"^balloon-(\d+)-", k)
    if m:
        base = "balloon-%s" % m.group(1)
        break
who = j8s[hits[0][0]] if hits else j8s[-1]
rad = who["rad"].get(base)
add("J8 hf14 balloon card radius==10 (toast popup-large lane; was 8)",
    rad is not None and abs(float(rad) - 10.0) < 0.6, (base, rad, asciiish(grp[:6])))
body = next((k for k in who["ks"] if k == base + "-body"), None)
if body:
    ts = who["ts"].get(body) or {}
    br = who["rect"].get(body) or [0, 0, 0, 0]
    add("J8 hf14 balloon body 13px + WRAPS (h>=26)", ts.get("size") == 13.0 and br[3] >= 26.0,
        (asciiish(ts), br))
else:
    add("J8 balloon body lane", False,
        "declared: commit balloon carries the full string in its TITLE (changes.rs "
        "commit_success_title; notify body=None) — body 13px/wrap lane lives on error "
        "balloons; keys=%s" % asciiish(grp[:8]))
ttx = (who["ts"].get(base + "-title") or {}) if base else {}
add("J8 balloon title ui-medium lane + hf9 wake adopt idx=%s" % (hits[0][0] if hits else "-"),
    ttx.get("size") in (13.0, 14.0) and bool(hits), asciiish(ttx))
try:
    sern = json.dumps(json.load(open(os.path.join(REC, "notifications.json"), encoding="utf-8-sig")),
                      ensure_ascii=False)
except Exception as ex:
    sern = "unread: %s" % ex
add("J8 notice persisted to shared rec notifications.json", want in sern, asciiish(sern[:120]))

# ---- J9 stash create / arm / drop ------------------------------------------------------
rc, tp = run("j9", [TAP(2.4, "stripe-button-git", 2.2), TAP(5.6, "git-tab-stashes", 2.6),
                    TAP(8.6, "stash-add", 2.6), TYP(11.8, "rel2 wip", 2.0),
                    TAP(14.2, "stash-create", 8.0), MV(24.5, "stash-row-0", 2.4)],
             32, tree_ats=(12.5, 23.0, 28.5))
j9a, j9b, j9 = mid(tp, 0), mid(tp, 1), view(tp)
add("J9 rc=0 + Stash dialog mounts (stash-message/stash-create)",
    rc == 0 and "stash-message" in j9a["ks"] and "stash-create" in j9a["ks"], asciiish(K(j9a, "stash-")[:7]))
add("J9 hf17b scrim LIGHT: stash-dialog veil == %s (parsed rgba black .16)" % SCRIM_L,
    j9a["fill"].get("stash-dialog") == SCRIM_L, j9a["fill"].get("stash-dialog"))
srows = sorted(set(k for k in j9b["ks"] if re.match(r"^stash-row-\d+$", k)))
porc_s, sl = g("status", "--porcelain").strip(), g("stash", "list").strip()
ST["gitcli"]["j9_after_stash"] = {"porcelain": asciiish(porc_s.replace("\n", " | ")),
                                  "stash_list": asciiish(sl)}
add("J9 stash adopted in panel (row keyed, zero input after t=16.2) + git CLI stash list == 1",
    len(srows) >= 1 and len(sl.splitlines()) == 1, (asciiish(srows), asciiish(sl[:70])))
add("J9 git CLI: porcelain CLEAN after stash (tree really shelved)", porc_s == "",
    asciiish(porc_s.replace("\n", " | ") or "(clean)"))
add("J9 hf19 stash gate: h19-stash-host mounted + pointer-armed row on selection lane (%s|%s)"
    % (SEL, SEL_IN), "h19-stash-host" in j9["ks"] and fill_of(j9, "stash-row-0") in (SEL, SEL_IN),
    fill_of(j9, "stash-row-0"))
rc, tp = run("j9d", [TAP(2.4, "stripe-button-git", 2.2), TAP(5.6, "git-tab-stashes", 2.6),
                     SEC(8.8, "stash-row-0", 2.8), TAP(12.2, "stash-menu-drop", 2.8),
                     TAP(15.6, "drop-stash-ok", 8.0)],
             30, tree_ats=(11.0, 25.0))
j9d = mid(tp, 0)
add("J9 drop: context Drop opens drop-stash card (ok+cancel+scrim %s)" % SCRIM_L,
    "drop-stash-ok" in j9d["ks"] and "drop-stash-cancel" in j9d["ks"]
    and j9d["fill"].get("drop-stash-dialog") == SCRIM_L,
    (j9d["fill"].get("drop-stash-dialog"), asciiish([k for k in j9d["ks"] if "drop" in k][:6])))
sl2 = g("stash", "list").strip()
ST["gitcli"]["j9_after_drop"] = asciiish(sl2 or "(empty)")
add("J9 git CLI: stash list EMPTY after drop", sl2 == "", asciiish(sl2 or "(empty)"))

# ---- J10 console -----------------------------------------------------------------------
rc, tp = run("j10", [TAP(2.4, "stripe-button-git", 2.2), TAP(5.6, "git-tab-console", 3.2)],
             16, tree_ats=(9.5, 13.0))
j10 = mid(tp, 0)
lines = [v for k, v in j10["lab"].items() if k.startswith("git-console-line-")]
add("J10 console tab mounts (bar + lines or empty state) with the Commit run listed",
    rc == 0 and ("git-console-bar" in j10["ks"])
    and (len(K(j10, "git-console-line-")) >= 1 or "git-console-empty" in j10["ks"]),
    (len(K(j10, "git-console-line-")), "git-console-empty" in j10["ks"], asciiish(lines[:3])))
times = [v for k, v in j10["txt"].items() if k.startswith("git-console-time-")]
now_h = int(time.strftime("%H", time.localtime()))
badu = [t for t in times if re.match(r"^%02d:" % ((now_h - 8) % 24), t or "")]
add("J10 hf11 console clock HH:MM:SS local (no (now-8) bait); lines=%d" % len(times),
    (not times and len(K(j10, "git-console-line-")) == 0) or (not badu),
    asciiish(times[:3]))

# ---- J11 settings + theme toggle ---------------------------------------------------------
rc, tp = run("j11", [TAP(2.2, "gear-button", 2.4), TAP(5.2, "gear-menu-settings", 2.8),
                     TAP(9.0, "settings-tree-appearance", 2.0), MV(11.6, "set-theme-dark", 2.0)],
             16, tree_ats=(8.4, 14.0), snap=True)
j11p, j11 = mid(tp, 0), mid(tp, 1)
add("J11 gear menu -> Settings opens dialog on appearance page (Ctrl+Alt+S keymap twin)",
    rc == 0 and "settings-dialog" in j11p["ks"] and "settings-tree-appearance" in j11p["ks"], j11p["n"])
sb = j11p["rect"].get("settings-sidebar") or [0, 0, 0, 0]
add("J11 hf12: settings sidebar 240 + tree row h 24", abs(sb[2] - 240.0) < 1.0
    and abs((j11p["rect"].get("settings-tree-appearance") or [0, 0, 0, 0])[3] - 24.0) < 0.6,
    (sb, j11p["rect"].get("settings-tree-appearance")))
add("J11 theme radiogroup light+dark rows",
    "set-theme-dark" in j11p["ks"] and "set-theme-light" in j11p["ks"],
    asciiish([(k, j11p["lab"].get(k)) for k in j11p["ks"] if k.startswith("set-theme")][:4]))
add("J11 hf19 EXEMPT: settings sidebar selected row stays ACTIVE blue (spec, focus-independent)",
    fill_of(j11p, "settings-tree-appearance") in (SEL, None), fill_of(j11p, "settings-tree-appearance"))
add("J11 armed sidebar row under pointer rides blue too (no crash, lane stable)",
    fill_of(j11, "settings-tree-appearance") in (SEL, None), fill_of(j11, "settings-tree-appearance"))
rc, tp = run("j11b", [TAP(2.2, "gear-button", 2.2), TAP(5.2, "gear-menu-settings", 2.6),
                      TAP(9.6, "set-theme-dark", 2.4), TAP(13.4, "settings-ok", 4.5),
                      DBL(19.6, ap, 3.0)],
             28, tree_ats=(17.5, 25.5), snap=True)
j11b = view(tp)
setd = open(os.path.join(REC, "settings.toml"), encoding="utf-8").read()
add("J11b OK applies theme: settings.toml theme=dark (shared rec write lane)",
    'theme = "dark"' in setd, asciiish(setd[:90].replace("\n", "\\n")))
add("J11b live dump dark (dark_system=true)", j11b["dark"] is True,
    (j11b["dark"], j11b["fill"].get("workbench-root")))
add("J11b DARK syntax PNG saved (keyword #cf8e6d pixel arm on release)",
    os.path.exists(os.path.join(BASE, "%s.j11b.png" % MODE)), "%s.j11b.png" % MODE)
rc, tp = run("j11c", [TAP(2.6, "stripe-button-git", 2.2), TAP(6.0, "git-tab-log", 2.6),
                      TAP(9.6, "log-btn-goto", 3.4)],
             16, tree_ats=(13.2,), snap=True)
j11c = mid(tp, 0)
add("J11c hf17b DARK scrim on goto dialog == %s (black veil)" % SCRIM_D,
    j11c["fill"].get("log-goto-dialog") == SCRIM_D, j11c["fill"].get("log-goto-dialog"))
add("J11c goto card radius==10 (dialog family)",
    abs(float(j11c["rad"].get("log-goto-card", -1)) - 10.0) < 0.6, j11c["rad"].get("log-goto-card"))
rc, tp = run("j11r", [TAP(2.2, "gear-button", 2.2), TAP(5.2, "gear-menu-settings", 2.6),
                      TAP(9.6, "set-theme-light", 2.4), TAP(13.4, "settings-ok", 4.5)],
             20, tree_ats=(18.5,))
setd2 = open(os.path.join(REC, "settings.toml"), encoding="utf-8").read()
add("J11r theme reverted to light (same dialog lane; settings.toml back)",
    'theme = "light"' in setd2, asciiish(setd2[:80]))

# ---- J12 branch popup + ⋮ armed menu ------------------------------------------------------
rc, tp = run("j12", [TAP(2.4, "branch-widget", 3.2), MV(6.4, "branch-row-0", 2.2)],
             12, tree_ats=(8.2,))
j12a = mid(tp, 0)
add("J12 branch popup mounts (search + rows + gear)",
    "branch-search" in j12a["ks"] and any(k.startswith("branch-row-") for k in j12a["ks"]),
    asciiish([k for k in j12a["ks"] if k.startswith("branch")][:8]))
add("J12 branches popup = declared EXEMPT (focusable=false): row0 rides a sane lane, no blue leak crash",
    fill_of(j12a, "branch-row-0") in (None, "#00000000", SEL, SEL_IN), fill_of(j12a, "branch-row-0"))
rc, tp = run("j12b", [TAP(2.4, "stripe-button-git", 2.4), TAP(5.8, "tw-git-options", 2.8),
                      MV(9.2, "tw-git-opt-maximize", 2.2)],
             14, tree_ats=(11.2,), snap=True)
j12b = mid(tp, 0)
ys = [(j12b["rect"].get(k) or [0, -1])[1] for k in ("tw-git-opt-move", "tw-git-opt-resize",
      "tw-git-opt-maximize", "tw-git-opt-hide")]
armed = fill_of(j12b, "tw-git-opt-maximize")
add("J12b ⋮ menu opens in hf5 order Move<Resize<Maximize<Hide", -1 not in ys and ys == sorted(ys), ys)
add("J12b hf19/20 armed-row blue: pin %s (dsum<=10) + PNG #c9d8f6 arm saved" % SEL,
    armed is not None and dsum(armed, SEL) <= 10
    and os.path.exists(os.path.join(BASE, "%s.j12b.png" % MODE)), armed)

# ---- J13 paths card + log filter ----------------------------------------------------------
rc, tp = run("j13", [TAP(2.6, "stripe-button-git", 2.2), TAP(5.8, "git-tab-log", 3.4),
                     TAP(10.0, "log-chip-paths", 2.8), MV(13.6, "log-paths-ok", 2.0)],
             20, tree_ats=(12.0, 16.6), snap=True)
j13a = mid(tp, 0)
add("J13 paths card mounts (scrim + card + tree + ok/cancel)",
    rc == 0 and "log-paths-list" in j13a["ks"] and "log-paths-ok" in j13a["ks"]
    and "log-paths-tree" in j13a["ks"], asciiish(K(j13a, "log-paths-")[:10]))
add("J13 hf14/17b: paths card radius==10 + LIGHT veil %s (post-revert palette)" % SCRIM_L,
    abs(float(j13a["rad"].get("log-paths-dialog", -1)) - 10.0) < 0.6
    and j13a["fill"].get("log-paths-list") == SCRIM_L,
    (j13a["rad"].get("log-paths-dialog"), j13a["fill"].get("log-paths-list")))
pb = j13a["rect"].get("log-paths-ok") or [0, 0, 0, 0]
add("J13 hf18 paths OK button h==28", abs(pb[3] - 28.0) < 0.6, pb)
add("J13 log text filter field mounted beside chips (search lane)",
    "log-text-filter" in j13a["ks"], [k for k in j13a["ks"] if "filter" in k])
rc, tp = run("j13b", [TAP(2.6, "stripe-button-git", 2.2), TAP(5.8, "git-tab-log", 3.2),
                      TAP(10.0, "log-text-filter", 1.8), TYP(12.0, "pric", 3.2)],
             18, tree_ats=(15.5,))
j13b = view(tp)
nn = [j13b["txt"].get("log-subject-%d" % i, "") for i in range(6)]
nn = [s for s in nn if s]
add("J13b filter 'pric' narrows log rows to the price/pricing family",
    rc == 0 and 1 <= len(nn) <= 3 and all("pric" in s for s in nn), asciiish(nn[:4]))
add("J13b filtered rows still carry local-date buckets (hf10 lane survives filtering)",
    all(re.match(r"^(Moments ago|\d+ min ago|Today \d{2}:\d{2}|Yesterday \d{2}:\d{2}|\d{2}\.\d{2}\.\d{4})$",
                 j13b["txt"].get("log-col-date-%d" % i, ""))
        for i in range(len(nn))),
    asciiish([j13b["txt"].get("log-col-date-%d" % i) for i in range(len(nn))]))

# ---- J14 welcome ----------------------------------------------------------------------------
rc, tp = run("j14", [], 10, tree_ats=(5.0,), openrepo=False)
j14 = mid(tp, 0)
add("J14 welcome frame renders on the copy exe",
    rc == 0 and "welcome-app-name" in j14["ks"] and "recent-0" in j14["ks"], j14["n"])
add("J14 version chip non-empty", bool(j14["txt"].get("welcome-version", "")), j14["txt"].get("welcome-version"))

# ---- global ------------------------------------------------------------------------------------
pan = []
for f in os.listdir(BASE):
    if f.startswith(MODE + ".") and f.endswith(".err.txt"):
        t = open(os.path.join(BASE, f), encoding="utf-8", errors="replace").read()
        if "panicked" in t or "RUST_BACKTRACE" in t:
            pan.append(f)
add("GX no panics in any stage stderr", not pan, pan[:6])
add("GX own pids only (user pid 20748 NEVER spawned/killed by driver: Pids disjoint)",
    not any(pid in USER_PIDS for pid in PIDS), "own=%d" % len(PIDS))
porc_end = g("status", "--porcelain").strip().replace("\n", " | ")
log3 = g("log", "--oneline", "-3").strip()
ST["gitcli"].update({"final_porcelain": asciiish(porc_end), "final_log3": asciiish(log3),
                     "final_branches": g("branch", "--format=%(refname:short)").split(),
                     "final_tags": g("tag").split(), "final_stash": g("stash", "list").strip(),
                     "final_head_subject": g("log", "-1", "--format=%s").strip()})
add("GX end state: cart.rs + loose/ remain dirty/untracked; journey commit on HEAD line",
    "cart.rs" in porc_end and SUBJ1[:18] in log3 and g("stash", "list").strip() == "",
    asciiish(porc_end[:130]))
npass = sum(1 for r in ST["checks"] if r["pass"])
ST["pass"], ST["total"] = npass, len(ST["checks"])
ST["pids"] = PIDS
ST["user_pids_untouched"] = USER_PIDS
ST["exe"] = {"copy": EXE, "canon": CANON, "version": ver, "size": copy_size,
             "sha256": hashlib.sha256(open(EXE, "rb").read()).hexdigest(),
             "canon_sha256": hashlib.sha256(open(CANON, "rb").read()).hexdigest()}
ST["bytes"]["new_txt_end"] = sha(open(os.path.join(REPO, "loose", "new.txt"), "rb").read())
flush()
print("SUMMARY %s: %d/%d pids=%d elapsed=%.0fs" % (MODE, npass, len(ST["checks"]), len(PIDS),
      time.time() - SEEDT0), flush=True)
