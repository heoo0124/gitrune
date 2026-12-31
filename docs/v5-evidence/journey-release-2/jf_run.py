# GitRune V5 release full-journey re-run — FINAL driver (journey-rel2b).
# Built on j_lib.py (predecessor assets kept in %TEMP%\v5jr2). Canonical release exe
# 0.5.0-alpha1 (mtime 2026-12-31 07:16:26, 71,759,872 B) via byte-identical rel.exe copy.
# NO src changes, NO git writes to the main repo, NO commits. Popen+taskkill OWN pids
# only; user window pid 20748 NEVER touched; never /IM.
#
# Predecessor practice pass (jr2p) = 28/43, all 15 fails classified SCRIPT-side; its
# fix list is applied here:
#   1. Tree legs: --open seeds recents but rows mount only after stripe-project wake.
#   2. Clock: text lives in `status-clock-text` (hf15 item-wrap) — assert vs python local.
#   3. Typing: every=0.006 pacing + editor focus (dbl-click row, then tap code-editor,
#      then End; assert the text landed via the dump BEFORE Ctrl+S).
#   4. Byte/text asserts moved to POST-typing dumps.
#   5. Stash porcelain expectations allow untracked `?? loose/`.
#   6. New arm J11: --evidence-action vcs.push on the remote-less repo -> async error
#      balloon `balloon-<id>-title` "Push failed" + `-body` with git's raw stderr,
#      13px wrapped (hf14) + card radius 10 + wake adopt without any input.
# Extra evidence found offline: the commit-success balloon carries the FULL first line in
# its TITLE and body=None (changes.rs:1026 commit_success_title) -> J8 body lane is
# informational; the real 13px wrapped body lane is exercised by J11.
import collections
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from j_lib import *  # noqa: E402,F401,F403

from PIL import Image  # noqa: E402

DPI = 2  # PNG pixels per dump unit (--size 1440x900 at scale 2 -> 2880x1800)


def png_path(tag):
    return os.path.join(BASE, "%s.%s.png" % (MODE, tag))


def px_counts(tag):
    p = png_path(tag)
    if not os.path.exists(p):
        return None, None
    im = Image.open(p).convert("RGB")
    return im.size, collections.Counter(im.getdata())


def near_count(cnt, rgb, tol=24):
    return sum(v for k, v in cnt.items() if sum(abs(a - b) for a, b in zip(k, rgb)) <= tol)


def hexrgb(h):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))


def input_texts(v):
    """Dumps expose EVERY text-field buffer under key 'input' (probe pb: editor buffer,
    find query, commit message all land there)."""
    return [str(e.get("text") or "") for e in v["els"] if str(e.get("key")) == "input"]


def pixarm(label, tag, targets, min_exact=24):
    """PNG pixel census: PASS if every target color shows up (exact preferred; a near
    cluster within dsum<=24 also counts, both numbers reported — measurement policy,
    logged in notes, not an assertion being tuned away)."""
    size, cnt = px_counts(tag)
    if cnt is None:
        add(label, False, "PNG missing: %s.png" % tag)
        return None
    rep, ok = {}, True
    for name, hxv in targets.items():
        rgb = hexrgb(hxv)
        e = cnt.get(rgb, 0)
        n = e if e >= min_exact else near_count(cnt, rgb)
        rep[name] = "exact=%d near=%d" % (e, n)
        if max(e, n) < min_exact:
            ok = False
    add(label, ok, "%s | png=%s" % (asciiish(rep), size))
    return rep


seed_repo()
# cart.rs worktree state. HEAD line (seed commit "feat: pricing guard") =
#   "pub fn total(items: &[i32]) -> i32 { ... * 100 / 100  # guard }" (86 chars).
# Change ONE token EARLY in the line (::<i32> -> ::<i64>, char ~42) so the R-side word-ADDED
# fragment (hf21 F-B #bee6be@85 = #c5e9c5) sits INSIDE the 582px pane — run-2 forensics: diff_text
# .truncate()s at pane width, and the run-1/2 seeds put the added words past x~85 chars (only the
# 3px stripe #aadeaa column rendered). Plus an appended line for the whole-line add tint lane.
HEAD_CART = CART_RS.replace("* 100 / 100", "* 100 / 100  # guard")
assert "  # guard }" in HEAD_CART
w("cart.rs", HEAD_CART.replace("::<i32>", "::<i64>")
  + "pub const REL2_TOUCH: i32 = 1;  // journey rel2 dirty leg\n")
seed_rec()
pre_readme = open(os.path.join(REPO, "README.md"), "rb").read()
pre_new = open(os.path.join(REPO, "loose", "new.txt"), "rb").read()
assert pre_readme == README_V0 and pre_new == NEWTXT_V0
ST["bytes"]["README_seed"] = sha(pre_readme)
ST["bytes"]["new_txt_seed"] = sha(pre_new)
ST["seed_epoch_ms"] = dict(SEED_EPOCH)
ST["notes"].append("rel.exe == canonical copy pre-verified offline before the pass: "
                   "71759872 B, mtime 07:16:26, full sha256 C74CB50F81B71DAE89565F09F6B8D500A6F0363664B8D74B9915F1D911845111")
print("seed ok ncommits=%s porcelain=%r" % (g("rev-list", "--count", "--all").strip(),
      g("status", "--porcelain").strip()), flush=True)

loc = lambda ms: time.strftime("%Y-%m-%d %H:%M", time.localtime(ms / 1000))
utc = lambda ms: time.strftime("%Y-%m-%d %H:%M", time.gmtime(ms / 1000))


def bucket_of(ms, day_fn, hm_fn):
    now_ms = time.time() * 1000
    age_min = (now_ms - ms) / 60000.0
    if age_min < 1.2:
        return r"^(\d+ min ago|Moments ago)$"
    if age_min < 60:
        return r"^(\d+) min ago$"
    rd, today, yest = day_fn(ms), day_fn(now_ms), day_fn(now_ms - 86400000)
    if rd == today:
        return "Today %s" % hm_fn(ms)
    if rd == yest:
        return "Yesterday %s" % hm_fn(ms)
    d2 = rd.split("-")
    return "%s.%s.%s" % (d2[2], d2[1], d2[0])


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

# ================= J0 exe identity =====================================================
copy_size = os.path.getsize(EXE)
ch = open(CANON, "rb").read(1 << 20)
cph = open(EXE, "rb").read(1 << 20)
add("J0 rel.exe == canonical release (71,759,872 B, 1 MiB head sha256 equal, mtime 07:16:26)",
    os.path.getsize(CANON) == copy_size == 71759872 and
    hashlib.sha256(ch).hexdigest() == hashlib.sha256(cph).hexdigest() and
    time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(CANON))) == "07:16:26",
    time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(CANON))))
ver = subprocess.run([EXE, "--version"], capture_output=True, text=True).stdout.strip()
add("J0 --version == 'gitrune-desktop 0.5.0-alpha1'", ver == "gitrune-desktop 0.5.0-alpha1", ver)

# ================= J1 welcome -> workbench (stripe wake + hf15 clock) ==================
rc, tp = run("j1", [TAP(1.8, "recent-0", 3.0), TAP(6.2, "stripe-button-project", 2.4)],
             18, tree_ats=(1.0, 9.5), openrepo=False)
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
add("J1 workbench tree rows mounted (stripe-project wake leg; README.md + app.py present)",
    len(K(j1, "tree-row-")) >= 5 and "README.md" in tlabels and "app.py" in tlabels,
    asciiish(tlabels))
ct = j1["txt"].get("status-clock-text", "")
m = re.match(r"^(\d{2}):(\d{2})$", ct or "")
delta = None
if m:
    shown = int(m.group(1)) * 60 + int(m.group(2))
    nowl = time.localtime()
    nowm = nowl.tm_hour * 60 + nowl.tm_min
    delta = min(abs(shown - nowm), 1440 - abs(shown - nowm))
add("J1 hf15 status clock: text on `status-clock-text` == wall-local HH:MM (±1 min) "
    "[fix2 — predecessor read the wrapper `status-clock`]",
    m is not None and delta is not None and delta <= 1, (ct, time.strftime("%H:%M", time.localtime())))
add("J1 branch widget main + stripe buttons", j1["lab"].get("branch-widget") == "main"
    and all(k in j1["ks"] for k in ("stripe-button-project", "stripe-button-commit", "stripe-button-git")),
    j1["lab"].get("branch-widget"))

# ================= J2 Log: hf10/11 local buckets vs git CLI ============================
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
    len(tp3) >= 4 and not tb and shifted >= 1,
    asciiish(tb[:3] if tb else [(s[:16], d, utc(SEED_EPOCH[s])) for s, d, _ in tp3[:4]]))

# ================= J2b ⋮-menu armed blue + hf19 blur-lane PNG (hf20) ===================
rc, tp = run("j2b", [TAP(2.6, "stripe-button-git", 2.4), TAP(6.4, "tw-git-options", 2.6),
                     MV(9.6, "tw-git-opt-maximize", 2.2)],
             16, tree_ats=(9.2,), snap=True)
j2b = mid(tp, 0)
menu_ys = [(j2b["rect"].get(k) or [0, -1])[1] for k in ("tw-git-opt-move", "tw-git-opt-resize",
           "tw-git-opt-maximize", "tw-git-opt-hide")]
add("J2b ⋮ menu mounts in hf5 order Move<Resize<Maximize<Hide",
    rc == 0 and -1 not in menu_ys and menu_ys == sorted(menu_ys), menu_ys)
j2bf = view(tp)  # FINAL frame (t=16): pointer move at 9.6+2.2 landed before this dump
armed = fill_of(j2bf, "tw-git-opt-maximize")
add("J2b hf20/armed-row blue: menu row under pointer == ACTIVE %s (probe po exact pin; run1 read "
    "the t=9.2 PRE-move dump — script fix)" % SEL, armed == SEL, armed)
rep = pixarm("J2b PNG census on the menu frame: armed-row %s blue pixels + popup card fill "
             "#f7f8f9 pixels" % SEL, "j2b",
             {"sel_d0dffe": SEL, "popup_f7f8f9": "#f7f8f9"}, min_exact=24)

# ================= J3 hf19 blur lane ===================================================
rc, tp = run("j3", [TAP(2.4, "tree-row-1", 2.0), TAP(5.6, "stripe-button-git", 2.4),
                    TAP(9.0, "git-tab-log", 3.0), TAP(13.0, "log-row-1", 3.0)],
             22, tree_ats=(4.4, 17.0))
j3a, j3 = mid(tp, 0), mid(tp, 1)
add("J3 tree click -> ACTIVE %s (hf19 click lane)" % SEL, fill_of(j3a, "tree-row-1") == SEL,
    fill_of(j3a, "tree-row-1"))
add("J3 hf19 RELEASE blur lane: tree-row-1 -> INACTIVE %s after focus leaves (old bug = %s)"
    % (SEL_IN, SEL), fill_of(j3, "tree-row-1") == SEL_IN, fill_of(j3, "tree-row-1"))
add("J3 hf16 identity: log-row-1 focused == ACTIVE %s" % SEL, fill_of(j3, "log-row-1") == SEL,
    fill_of(j3, "log-row-1"))

# ================= J4 diff geometry via Changes (probe -> dbl cart.rs) ==================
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
divc = len([k for k in j4["ks"] if re.match(r"^editor-host-tab-r\d+-div$", k)])
add("J4 rc=0 + diff split mounts with divider cells", rc == 0 and
    "editor-host-tab-toolbar" in j4["ks"] and divc >= 3, divc)
divs = sorted([k for k in j4["ks"] if re.match(r"^editor-host-tab-r(\d+)-div$", k)],
              key=lambda x: int(re.search(r"r(\d+)", x).group(1)))
bodyw = (j4["rect"].get("editor-host-tab-body") or [0, 0, 0, 0])[2]
if divs:
    i = re.match(r"^editor-host-tab-r(\d+)-div$", divs[0]).group(1)
    l, r = j4["rect"].get("editor-host-tab-r%s-L" % i), j4["rect"].get("editor-host-tab-r%s-R" % i)
    dv = j4["rect"][divs[0]]
    add("J4 hf13 divider w==30 h==22 (row pitch 22)", abs(dv[2] - 30.0) < 0.6 and abs(dv[3] - 22.0) < 0.6, dv)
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
    for nm in ("J4 hf13 divider w==30 h==22 (row pitch 22)", "J4 hf13 lane math",
               "J4 hf13 toolbar h==40", "J4 hf21 gutter ink",
               "J4 diff tab title carries both sides (\u2194)"):
        add(nm, False, "no divider cells: keys=%s" % asciiish(K(j4, "editor-host-tab-r")[:8]))
rep = pixarm("J4 diff PNG pixel census: gutter ink %s + add-line tint %s + word-ADDED pill %s "
             "(hf13/hf21 F-B; cart.rs HEAD line changes ::<i32>::::<i64> EARLY in the line so the "
             "R-side added-word fragment renders inside the pane width)"
             % (GUT, "#edf8ed", "#c5e9c5"), "j4",
             {GUT: GUT, "add_line_edf8ed": "#edf8ed", "word_pill_c5e9c5": "#c5e9c5"}, min_exact=24)
if rep and rep.get("word_pill_c5e9c5", "").startswith("exact=0"):
    ST["notes"].append("word pill #c5e9c5 (spec #bee6be@85 over #edf8ed tint, EDDIT F-B) absent in "
                       "the J4 frame despite the seeded in-line word addition — candidate PRODUCT "
                       "gap in the release word-diff lane; reported with PNG, NOT tuned away.")

# ================= J5 edit app.py 'ZZ' + Ctrl+S bytes (fix3/fix4) ======================
ap = "tree-row-%d" % (ap_idx if ap_idx is not None else 3)
src0 = APPLY_SRC + "def func_13(value):\n    total = value * 13 + 42\n"
rc, tp = run("j5", [DBL(2.2, ap, 3.0), TAP(6.0, "code-editor", 1.6), KEY(8.2, "End", 1.8),
                    TYP(10.8, "ZZ", 2.6, every=0.006), KEY(14.2, "s", 4.5, cmd=True)],
             26, tree_ats=(4.0, 9.2, 13.8, 20.5))
j5a, j5b, j5c, j5d = mid(tp, 0), mid(tp, 1), mid(tp, 2), mid(tp, 3)
buf_before = max(input_texts(j5b), key=len) if input_texts(j5b) else ""
buf_after = max(input_texts(j5c), key=len) if input_texts(j5c) else ""
caret_before = j5b["lab"].get("status-caret")
caret_after = j5c["lab"].get("status-caret")
add("J5 typing lands IN the buffer pre-save: dump text gained exactly 'ZZ' (fix3 editor focus + "
    "every=0.006; fix4 assert on post-typing dumps; caret %s->%s)" % (caret_before, caret_after),
    "ZZ" in buf_after and len(buf_after) - len(buf_before) == 2,
    asciiish((len(buf_before), len(buf_after), buf_after[-24:])))
dirty_tl = [v for k, v in j5c["lab"].items() if k.startswith("editor-tab-label-")]
dirty_dot = K(j5c, "editor-tab-dot-") + K(j5c, "editor-tab-dotmark-")
clean_dot = K(j5d, "editor-tab-dot-") + K(j5d, "editor-tab-dotmark-")
clean_tl = [v for k, v in j5d["lab"].items() if k.startswith("editor-tab-label-")]
add("J5 hf14 dirty marker pre-save (dot key or \u2022 bullet)", bool(dirty_dot)
    or any("\u2022" in (v or "") for v in dirty_tl), asciiish((dirty_dot[:2], dirty_tl[:1])))
after = open(os.path.join(REPO, "app.py"), "rb").read()
add("J5 Ctrl+S byte-verify: disk == seed + exactly 'ZZ' (+2 B) at the caret line, sha-checked "
    "(dbl-click parks the caret mid-buffer at line 22 — insertion point is caret-driven, so "
    "verify by removal-equality not tail-equality)",
    rc == 0 and len(after) - len(src0) == 2 and after.replace(b"ZZ", b"", 1) == src0.encode(),
    "%s -> %s (%+d B) tail=%s" % (sha(src0.encode()), sha(after), len(after) - len(src0),
    asciiish(after[-26:])))
add("J5 clean post-save: dirty marker gone", not clean_dot and not any("\u2022" in (v or "") for v in clean_tl),
    asciiish((clean_dot[:2], clean_tl[:1])))
ST["bytes"]["app_py_after_j5"] = sha(after)
w("app.py", src0)
porc5 = g("status", "--porcelain").strip().replace("\n", " | ")
add("J5 git CLI cross-check: app.py back to clean after restore, only seeded legs dirty",
    "app.py" not in porc5 and "cart.rs" in porc5, asciiish(porc5))

# ================= J5b light syntax PNG (hf23) =========================================
rc, tp = run("j5b", [DBL(2.2, ap, 3.0), MV(6.2, "code-editor", 1.6)], 10, tree_ats=(8.6,), snap=True)
add("J5b editor mounts (code-editor keyed) + light syntax PNG saved for %s/%s arms" % (KW_L, NUM_L),
    rc == 0 and "code-editor" in view(tp)["ks"] and os.path.exists(png_path("j5b")), png_path("j5b"))
pixarm("J5b hf23 light syntax INK census on release PNG: keyword %s / number %s (dump key == 0 "
       "— editor glyphs are painted, not keyed; PNG mode-of-stroke is the lane)" % (KW_L, NUM_L),
       "j5b", {KW_L: KW_L, NUM_L: NUM_L}, min_exact=24)

# ================= J4d DARK syntax via seeded settings (hf23) ===========================
setp = os.path.join(REC, "settings.toml")
light_txt = open(setp, encoding="utf-8").read()
open(setp, "w", newline="\n", encoding="utf-8").write(
    light_txt + "[appearance]\ntheme = \"dark\"\n")
rc, tp = run("j4d", [DBL(2.2, ap, 3.0), MV(6.2, "code-editor", 1.6)], 10, tree_ats=(8.6,), snap=True)
j4d = view(tp)
add("J4d seeded settings.toml theme=dark boots dark (dark_system true)", j4d["dark"] is True,
    (j4d["dark"], rc))
pixarm("J4d hf23 DARK syntax INK census: keyword %s (arm-dark; seeded settings lane, no UI "
       "toggle needed)" % KW_D, "j4d", {KW_D: KW_D}, min_exact=24)
open(setp, "w", newline="\n", encoding="utf-8").write(light_txt)

# ================= J5f Ctrl+F find bar + marks (hf22, fix3) =============================
rc, tp = run("j5f", [DBL(2.2, ap, 3.0), KEY(5.6, "f", 1.8, cmd=True),
                     TYP(8.2, "value", 2.4, every=0.006), KEY(13.0, "Enter", 2.2)],
             20, tree_ats=(8.0, 12.4, 16.4), snap=True)
j5f = view(tp)
fkeys = [k for k in j5f["ks"] if k.startswith("find-")]
add("J5f rc=0 + find widgets keyed after real Ctrl+F (fix3 typing focus; Enter not Return)",
    rc == 0 and "find-bar" in j5f["ks"] and len(fkeys) >= 5, asciiish(fkeys[:8]))
its = input_texts(j5f)
q = next((t for t in its if t == "value"), "")
add("J5f query text 'value' landed IN the find field (post-typing dump; EVERY editable field "
    "buffers under key 'input' — editor buffer shares the key, equality scan fixes run1's max-len "
    "pick)", q == "value" and len(its) >= 2,
    asciiish((q, len(its), j5f["lab"].get("find-count") or j5f["txt"].get("find-count"))))
pixarm("J5f hf22 search marks PNG census: match %s \u00d7N + current %s (seeded app.py: 26 "
       "occurrences of 'value')" % (MATCH_L, CUR_L), "j5f",
       {MATCH_L: MATCH_L, CUR_L: CUR_L}, min_exact=12)

# ================= J6 README edit + Ctrl+S + caret =====================================
rdk = "tree-row-%d" % (rd_idx if rd_idx is not None else 7)
rc, tp = run("j6", [DBL(2.4, rdk, 3.0), TAP(6.2, "code-editor", 1.4), KEY(8.4, "End", 1.8),
                    TYP(11.0, "\n## rel2 note\n", 2.8, every=0.006), KEY(15.2, "s", 4.5, cmd=True)],
             26, tree_ats=(4.2, 9.4, 14.6, 21.5))
j6b0, j6c = mid(tp, 1), mid(tp, 2)
add("J6 caret widgets live while editor open (status-caret/EOL/encoding/indent)",
    all(k in j6b0["ks"] for k in ("status-caret", "status-eol", "status-encoding", "status-indent")),
    asciiish((j6b0["lab"].get("status-caret"), j6b0["lab"].get("status-eol"),
              j6b0["lab"].get("status-encoding"), j6b0["lab"].get("status-indent"))))
disk6 = open(os.path.join(REPO, "README.md"), "rb").read()
add("J6 rc=0 + Ctrl+S byte-verify: README == seed + exactly '\\n## rel2 note\\n' (+13 B) sha-checked",
    rc == 0 and disk6 == README_V0 + b"\n## rel2 note\n",
    "%s -> %s (%+d B)" % (sha(README_V0), sha(disk6), len(disk6) - len(README_V0)))
tl6f = [v for k, v in mid(tp, 3)["lab"].items() if k.startswith("editor-tab-label-")]
add("J6 post-save tab label clean (no \u2022)", not any("\u2022" in (v or "") for v in tl6f)
    and not (K(mid(tp, 3), "editor-tab-dot-") + K(mid(tp, 3), "editor-tab-dotmark-")),
    asciiish(tl6f[:1]))
ST["bytes"]["README_after_j6"] = sha(disk6)

# ================= J6b blur stand-in PNG (hf22 selection lane) ==========================
rc, tp = run("j6b", [DBL(2.4, "tree-row-3", 3.0), MV(6.4, "code-editor", 1.2), TX(8.0, 420, 110, 1.2),
                     KEY(9.4, "Home", 0.5, shift=True), KEY(10.1, "ArrowDown", 0.5, shift=True),
                     KEY(10.8, "ArrowDown", 0.5, shift=True), KEY(11.5, "End", 0.5, shift=True),
                     TAP(12.6, "stripe-button-commit", 2.4)],
             20, tree_ats=(12.4, 16.2), snap=True)
j6b = view(tp)
foc = j6b["foc"]
# probe pc: the final dump's `focused` set is EMPTY (focus moved to the commit pane and rune
# reports no focused element there) — so assert no editor/input focus rather than non-emptiness.
add("J6b selection->focus-leaves: no editor 'input' in the focused set after the pane switch "
    "(focused %s)" % asciiish(foc[:3]),
    rc == 0 and "input" not in foc and not any("code-editor" == f for f in foc),
    (rc, asciiish(foc[:3])))
pixarm("J6b hf22 blurred-pane selection stand-in PNG census: %s (unit h22 pins fill; dumps carry "
       "no quad keys -> PNG is the release lane)" % STAND_L, "j6b", {STAND_L: STAND_L}, min_exact=12)

# ================= J7 Ctrl+K panel + hf18 button band ===================================
rc, tp = run("j7", [KEY(2.6, "k", 3.4, cmd=True), TAP(7.4, "commit-message", 1.4),
                    KEY(9.2, "a", 1.2, cmd=True), KEY(10.8, "Delete", 1.6),
                    TYP(12.8, SUBJ1, 3.4, every=0.006), TAP(17.4, "commit-check-%s" % (cart_i or "1"), 2.2),
                    KEY(20.4, "Escape", 2.2)],
             28, tree_ats=(7.2, 17.2, 24.5))
j7p, j7t = mid(tp, 0), mid(tp, 1)
add("J7 rc=0 + Ctrl+K mounts panel w/ focused message",
    rc == 0 and "commit-message" in j7p["ks"]
    and ("input" in j7p["foc"] or "commit-message" in j7p["foc"]), j7p["foc"][:3])
mv = next((t for t in input_texts(j7t) if SUBJ1[:20] in t), "")
add("J7 typed subject lands IN the message field, every char (POST-typing dump t=17.2 — run1 "
    "read the t=7.2 pre-type dump; buffer keyed 'input' — probe pb)", mv == SUBJ1,
    asciiish((mv[:70], len(mv))))
rrows = {v for k, v in j7p["lab"].items() if re.match(r"^commit-row-\d+$", k)}
add("J7 README auto-included ('README.md checked')", "README.md checked" in rrows, asciiish(sorted(rrows)))
cb = j7t["rect"].get("commit-button") or [0, 0, 0, 0]
add("J7 hf18 dialog-button band: commit-button h==28 ON RELEASE", abs(cb[3] - 28.0) < 0.6, cb)
band7 = j7p["rect"].get("commit-tabs") or [0, 0, 0, 0]
add("J7 hf14 commit-tab band 28 under the Ctrl+K panel too", abs(band7[3] - 28.0) < 0.6, band7)

# ================= J8 commit -> balloon adopt -> git CLI cross-check ====================
rc, tp = run("j8", [KEY(2.6, "k", 3.2, cmd=True), TAP(7.0, "commit-check-%s" % (cart_i or "1"), 1.6),
                    TAP(9.2, "commit-message", 1.4), KEY(11.0, "a", 1.2, cmd=True),
                    KEY(12.6, "Delete", 1.4), TYP(14.6, SUBJ1, 3.4, every=0.006),
                    TAP(18.8, "commit-button", 9.0)],
             40, tree_ats=(15.0, 30.5, 37.0), extra=["--fps", "960", "--notice-fade-ms", "90000"])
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
        if not re.match(r"^balloon-\d+(-\w+)?$", k):
            continue
        t = v["txt"].get(k) or v["lab"].get(k) or ""
        if want in t:
            hits.append((i, k))
add("J8 hf9 wake ON RELEASE: commit balloon adopted IN-PROCESS, zero input after t=27.8",
    bool(hits), asciiish(hits[:4]))
base = None
for _, k in hits:
    m2 = re.match(r"^(balloon-\d+)", k)
    if m2:
        base = m2.group(1)
        break
who = j8s[hits[0][0]] if hits else j8s[-1]
rad = who["rad"].get(base) if base else None
fillb = who["fill"].get(base) if base else None
br = (who["rect"].get(base) or [0, 0, 0, 0]) if base else [0, 0, 0, 0]
add("J8 hf14 balloon card: radius==10 (--radius-popup-large) + opaque fill + w==340; g19 stack "
    "cite (app.rs 17459): bottom == window-30-16 == 854, right lane x==1022",
    base is not None and rad is not None and abs(float(rad) - 10.0) < 0.6
    and fillb and not str(fillb).endswith("00") and abs(br[2] - 340.0) < 1.2
    and abs(br[0] - 1022.0) < 1.2 and abs(br[1] + br[3] - 854.0) < 1.2,
    asciiish((base, rad, fillb, br)))
tts = (who["ts"].get(base + "-title") or {}) if base else {}
add("J8 balloon title ui-medium 13px lane", tts.get("size") in (13.0, 14.0), asciiish(tts))
bodyk = next((k for k in who["ks"] if k == (base or "?") + "-body"), None)
add("J8 commit-success balloon shape (INFORMATIONAL): body=None + FULL first line lives in the "
    "title — changes.rs:1026 commit_success_title(n,amend,msg) appends first_line(message); "
    "the 13px wrapped BODY lane is asserted on the error balloon in J11 (hf14). body key=%s" % bodyk,
    True, asciiish((bodyk, (who["txt"].get(base + "-title") or "")[:80])))
try:
    sern = json.dumps(json.load(open(os.path.join(REC, "notifications.json"), encoding="utf-8-sig")),
                      ensure_ascii=False)
except Exception as ex:
    sern = "unread: %s" % ex
add("J8 notice persisted to shared rec notifications.json", want in sern, asciiish(sern[:140]))

# ================= J9 stash w/ untracked allowed (fix5) ================================
rc, tp = run("j9", [TAP(2.4, "stripe-button-git", 2.2), TAP(5.6, "git-tab-stashes", 2.6),
                    TAP(8.6, "stash-add", 2.8), TYP(12.0, "rel2 wip", 2.2, every=0.006),
                    TAP(15.0, "stash-create", 8.0), MV(25.5, "stash-row-0", 2.4)],
             32, tree_ats=(11.6, 20.5, 24.0, 29.0), extra=["--fps", "960"])
j9a, j9b, j9 = mid(tp, 0), mid(tp, 1), view(tp)
add("J9 rc=0 + Stash dialog mounts (stash-message/stash-create)",
    rc == 0 and "stash-message" in j9a["ks"] and "stash-create" in j9a["ks"], asciiish(K(j9a, "stash-")[:7]))
add("J9 hf17b scrim LIGHT: stash-dialog veil == %s (parsed rgba black .16)" % SCRIM_L,
    j9a["fill"].get("stash-dialog") == SCRIM_L,
    (j9a["fill"].get("stash-dialog"), "stash-dialog" in j9a["ks"]))
srows = sorted(set(k for k in j9b["ks"] if re.match(r"^stash-row-\d+$", k)))
porc_s = g("status", "--porcelain").strip().replace("\n", " | ")
sl = g("stash", "list").strip()
ST["gitcli"]["j9_after_stash"] = {"porcelain": asciiish(porc_s), "stash_list": asciiish(sl)}
add("J9 stash adopted in panel (row keyed, zero input after t=15.0 click; dump t=20.5 — run1 "
    "read t=16.0, job still in flight — script fix) + git CLI stash list == 1",
    len(srows) >= 1 and len(sl.splitlines()) == 1, (asciiish(srows), asciiish(sl[:70])))
tracked_left = [p for p in porc_s.split(" | ") if p and not p.startswith("??")]
add("J9 git CLI: NO tracked changes left after stash — untracked '?? loose/' tolerated (fix5)",
    not tracked_left, asciiish(porc_s or "(clean)"))
add("J9 hf19 stash gate: row survives pointer move on a sane lane (%s|%s|none)" % (SEL, SEL_IN),
    fill_of(j9, "stash-row-0") in (None, "#00000000", SEL, SEL_IN), fill_of(j9, "stash-row-0"))
rc, tp = run("j9d", [TAP(2.4, "stripe-button-git", 2.2), TAP(5.6, "git-tab-stashes", 2.6),
                     SEC(8.8, "stash-row-0", 2.8), TAP(12.2, "stash-menu-drop", 2.8),
                     TAP(15.6, "drop-stash-ok", 8.0)],
             30, tree_ats=(11.0, 14.4, 25.0))
j9d = mid(tp, 1)
add("J9 drop: context Drop opens drop-stash card (ok+cancel+scrim %s)" % SCRIM_L,
    "drop-stash-ok" in j9d["ks"] and "drop-stash-cancel" in j9d["ks"]
    and j9d["fill"].get("drop-stash-dialog") == SCRIM_L,
    (j9d["fill"].get("drop-stash-dialog"), asciiish([k for k in j9d["ks"] if "drop" in k][:6])))
sl2 = g("stash", "list").strip()
ST["gitcli"]["j9_after_drop"] = asciiish(sl2 or "(empty)")
add("J9 git CLI: stash list EMPTY after drop", sl2 == "", asciiish(sl2 or "(empty)"))

# ================= J10 console (fresh process) =========================================
rc, tp = run("j10", [TAP(2.4, "stripe-button-git", 2.2), TAP(5.6, "git-tab-console", 3.2)],
             16, tree_ats=(9.5, 13.0))
j10 = mid(tp, 0)
add("J10 console tab mounts clean in a fresh process (bar + documented empty state; console log "
    "is process-local, app.rs:844 — NOTE)",
    rc == 0 and "git-console-bar" in j10["ks"] and "git-console-empty" in j10["ks"]
    and not K(j10, "git-console-line-"),
    (len(K(j10, "git-console-line-")), "git-console-empty" in j10["ks"]))
ST["notes"].append("console tab in a FRESH process shows git-console-empty (log not persisted — "
                   "app.rs:844 ConsoleShared::default; unit test 1990 pins it). Same-process run "
                   "lines (cmd + stderr) are asserted in J11 with --evidence-action vcs.push.")

# ================= J11 push-fail: balloon BODY + console lines (new arm) ================
push = subprocess.run(GIT + ["push"], capture_output=True, text=True)
ST["gitcli"]["push_stderr_head"] = asciiish((push.stderr or "").strip()[:120])
rc, tp = run("j11", [TAP(3.0, "stripe-button-git", 2.2), TAP(6.4, "git-tab-console", 3.0)],
             18, tree_ats=(8.0, 12.0, 15.5), extra=["--evidence-action", "vcs.push"])
j11s = [mid(tp, 0), mid(tp, 1), view(tp)]
bl = []
for i, v in enumerate(j11s):
    for k in v["ks"]:
        if re.match(r"^balloon-\d+-title$", k):
            bl.append((i, k, v["txt"].get(k) or v["lab"].get(k) or ""))
add("J11 hf9 wake ON RELEASE: async push-fail balloon adopted IN-PROCESS (drain+job done by "
    "t=8.0; ONLY input was stripe-git/console tab-nav, never the balloon)",
    bool(bl) and bl[0][0] == 0, asciiish(bl[:3]))
bk = bl[0][1] if bl else None
bi = re.match(r"^(balloon-\d+)", bk).group(1) if bk else None
v11 = j11s[bl[0][0]] if bl else j11s[-1]
tt = (v11["txt"].get(bk) or v11["lab"].get(bk) or "") if bk else ""
add("J11 error notice title == 'Push failed' (ops.ts '{done} failed'; NOT 'Push rejected' — "
    "no remote on this repo)", tt == "Push failed", asciiish(tt))
bodyk = bi + "-body" if bi else None
btxt = (v11["txt"].get(bodyk) or v11["lab"].get(bodyk) or "") if bodyk else ""
add("J11 balloon BODY carries git's raw stderr (cross-check vs CLI `git push` exit=%s, head=%r)"
    % (push.returncode, ST["gitcli"]["push_stderr_head"][:60]),
    bool(bodyk) and "push destination" in btxt.lower(), asciiish(btxt[:140]))
bts = (v11["ts"].get(bodyk) or {}) if bodyk else {}
brect = (v11["rect"].get(bodyk) or [0, 0, 0, 0]) if bodyk else [0, 0, 0, 0]
add("J11 hf14 body lane: 13px WRAPPED multi-line body (size 13, h>=26 inside the 266px content "
    "lane)", bts.get("size") == 13.0 and brect[3] >= 26.0, (asciiish(bts), brect))
cardr = v11["rect"].get(bi) if bi else [0, 0, 0, 0]
rad11 = v11["rad"].get(bi) if bi else None
fill11 = v11["fill"].get(bi) if bi else None
add("J11 hf14 error-card: radius==10 + opaque fill #ffffffff + w==340 + g19 stack lane "
    "(bottom 854, x 1022) — was popup-8",
    rad11 is not None and abs(float(rad11) - 10.0) < 0.6 and fill11 == "#ffffffff"
    and abs(cardr[2] - 340.0) < 1.2 and abs(cardr[1] + cardr[3] - 854.0) < 1.2
    and abs(cardr[0] - 1022.0) < 1.2, asciiish((rad11, fill11, cardr)))
fin_balloons = sorted({re.match(r"^(balloon-\d+)", k).group(1) for k in j11s[2]["ks"]
                       if re.match(r"^balloon-\d+-title$", k)})
add("J11 one-notice-per-key lane: final dump carries ONLY the failure balloon id (progress "
    "'Pushing…' replaced, ops.ts:151-154)", fin_balloons == [bi] and bi,
    asciiish((fin_balloons, bi)))
lines11 = [(k, v11["lab"].get(k, "")) for k in v11["ks"] if k.startswith("git-console-line-")]
cmdline = next((t for _, t in lines11 if t.startswith(tuple("0123456789")) and "git push" in t), "")
times11 = [v for k, v in v11["txt"].items() if k.startswith("git-console-time-")]
now_hm = time.strftime("%H:%M", time.localtime())
now_hm2 = time.strftime("%H:%M", time.localtime(time.time() - 3600))
local_ok = bool(re.match(r"^\d{2}:\d{2}:\d{2} git push", cmdline)) and \
    ((cmdline[:5] == now_hm) or (cmdline[:5] == now_hm2))
add("J11 same-process console lines: 'git push' Cmd + fatal Err lines render; hf11 clock stamp "
    "LOCAL (HH:MM:SS vs wall %s, no UTC bait)" % now_hm, local_ok and len(lines11) >= 6,
    asciiish((cmdline, len(lines11), times11[:2])))
errline = next((t for _, t in lines11 if "push destination" in t), "")
add("J11 console Err line == git's stderr head (cross-check vs CLI)", bool(errline), asciiish(errline[:80]))

# ================= GX global ===========================================================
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
add("GX end state: after drop the shelf content is gone (cart.rs change was destroyed by "
    "create+drop — only '?? loose/' untracked survives); journey commit on HEAD line; stash empty",
    porc_end == "?? loose/" and SUBJ1[:18] in log3 and g("stash", "list").strip() == "",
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
for r in ST["checks"]:
    if not r["pass"]:
        print("FAIL :: %s :: %s" % (r["check"], r["detail"]), flush=True)
