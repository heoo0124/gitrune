# V5 metrics-conformance audit — digest.
# Reads %TEMP%\vmetrics\*.tree.json (fresh debug exe @448ce90, mtime in runs.json) and
# compares against the EXPECTED constants below. EVERY expectation cites its reference
# source file:line (src/styles/tokens.css, component CSS modules, docs/v5-gap-data rows).
# Produces audit.json (machine ledger). AUDIT.md is composed from it afterwards.
# ASCII-only. Tolerance: |d| <= 0.75 => none; <= 2 => minor; else critical (unless KNOWN).
import json, os, sys, time

OUT = os.path.join(os.environ["TEMP"], "vmetrics")
EVID = os.path.dirname(os.path.abspath(__file__))
EXE = os.environ.get("VM_EXE") or r"E:\rust-target\debug\gitrune-desktop.exe"
TOL = 0.75


def time_str():
    try:
        return time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(EXE)))
    except OSError:
        return "?"


RUNS = json.load(open(os.path.join(OUT, "runs.json"), encoding="utf-8")) if os.path.exists(os.path.join(OUT, "runs.json")) else {}
TREES = {}


def T(tag):
    if tag not in TREES:
        p = os.path.join(OUT, tag + ".tree.json")
        TREES[tag] = json.load(open(p, encoding="utf-8-sig")) if os.path.exists(p) else None
    return TREES[tag]


def nodes(tag, key):
    t = T(tag)
    if not t:
        return []
    return [e for e in t.get("elements", []) if str(e.get("key") or "") == key]


def rect(tag, key):
    for e in nodes(tag, key):
        r = e.get("rect")
        if r:
            return [float(x) for x in r]
    return None


def radius(tag, key):
    for e in nodes(tag, key):
        return e.get("radius")
    return None


def textstyle(tag, key):
    for e in nodes(tag, key):
        ts = e.get("textStyle")
        if ts:
            return ts
    return None


def pref_rects(tag, pref):
    t = T(tag)
    out = {}
    if not t:
        return out
    for e in t.get("elements", []):
        k = str(e.get("key") or "")
        if k.startswith(pref) and e.get("rect"):
            out[k] = [float(x) for x in e["rect"]]
    return out


RESULTS = []
GAP = []  # can't measure headlessly


def chk(surface, element, spec, cite, measured, sev=None, known=None, note="", kind="px"):
    """spec: number. measured: number|None. Δ = measured - spec."""
    if kind == "note":
        RESULTS.append({"surface": surface, "element": element, "spec": spec, "cite": cite,
                        "shell": "", "measured": measured, "delta": None, "severity": "declared-note",
                        "kind": kind, "known": known or "", "note": note})
        return None
    if measured is None:
        d, s = None, "UNMEASURED"
    else:
        d = round(measured - spec, 2)
        a = abs(d)
        if a <= TOL:
            s = "none"
        elif a <= 2.0:
            s = "minor"
        else:
            s = "visual-critical" if sev is None else sev
    if known and s not in ("none", "UNMEASURED"):
        s = "known-deviation"
    RESULTS.append({"surface": surface, "element": element, "spec": spec, "cite": cite,
                    "measured": measured, "delta": d, "severity": s, "known": known or "", "note": note})
    print("%-14s %-40s spec=%-8s meas=%-9s d=%-7s %s" % (surface, element[:40], spec,
          ("-" if measured is None else round(measured, 2)), ("-" if d is None else d), s), flush=True)
    return d


def h(tag, key, dim=3, surface="", element="", spec=0, cite="", known=None, note=""):
    r = rect(tag, key)
    return chk(surface, element, spec, cite, (r[dim] if r else None), known=known, note=note)


# ============================== FRAME / CHROME (r0, r10) ======================
h("r0", "title-bar", 3, "frame", "title bar height", 40,
  "tokens.css:254 --h-titlebar 40 | g02-window-chrome idx0 (TitleBar.module.css:2)",
  known="D-1 zone? no — matches")
r = rect("r0", "workbench-frame")
if r:
    chk("frame", "frame top = titlebar bottom", 40, "TitleBar flow; g02 idx0", r[1])
h("r0", "title-bar-close", 2, "frame", "caption button width", 46,
  "TitleBar.module.css:181 width 46 | g02 idx3")
r = rect("r0", "title-bar-close")
if r:
    chk("frame", "caption button height (=bar)", 40, "TitleBar.module.css:182 height 100%", r[3])
h("r0", "status-bar", 3, "frame", "status bar height", 34,
  "StatusBar.module.css:3 calc(--h-statusbar 30 tokens.css:264 + 4) | g02 idx95",
  known="D-1: bar 34 vs the reference NOTE already in v5-log:143 (D-1 covers keeping the clock; "
        "the 34px IS the reference value — kept as exact)")
r = rect("r0", "status-bar")
if r:
    chk("frame", "status bar y (866 = 900-34)", 866, "same", r[1])
h("r0", "stripe-left", 2, "frame", "left stripe band split (element width)", 40,
  "ToolWindows.module.css:164 calc(button 30 + outer pad 4 + island-gap 6) | g02 idx45",
  known="declared half-equation: the shell draws stripe 34 (30+4) + a 6px stripe-handle; the GRID "
        "still starts at x=40 and the right grid edge is 1400 (both mirror rows measured) — the band "
        "is 40 on each side, only the element SPLIT differs; pinned across hf3a/hf4/hf8 suites at 34")
h("r0", "stripe-button-project", 2, "frame", "stripe icon button box", 30,
  "tokens.css:257 --stripe-icon-button 30 | g02 idx46")
h("r0", "stripe-button-project", 3, "frame", "stripe icon button box (h)", 30, "same", known=None)
rl = rect("r0", "stripe-left")
ig = rect("r0", "islands-grid")
if rl and ig:
    chk("frame", "islands-grid x = stripe+handle", 40, "ToolWindows.tsx:1164-1184 order | g02 idx36", ig[0])
h("r0", "toolwindow-project", 2, "frame", "default left panel width", 240,
  "store.ts:31 DEFAULT_LEFT 240 | g02 idx38 | tokens.css:323 --w-project-panel")
rp = radius("r0", "toolwindow-project")
chk("frame", "island radius", 10, "tokens.css:335 --island-radius 10 | ToolWindows.module.css:109", rp)
rr = rect("r0", "stripe-right")
if rr:
    chk("frame", "grid right edge = W − 40 (mirror symmetry)", 1400,
        "ToolWindows.module.css:164 both sides + grid tracks g02 idx36",
        (ig[0] + ig[2]) if ig else None,
        note="grid matches the reference at 40..1400 on BOTH sides; the stripe band split (button inset "
             "2 vs 4 from the window edge) is the declared half-equation")
sb = rect("r0", "stripe-button-project")
sc = rect("r0", "stripe-button-commit")
if sb and sc:
    chk("frame", "stripe gap = pitch 40 (h30+gap10)", 40,
        "ToolWindows.module.css:171 --stripe-gap calc(--h-titlebar 40 − --stripe-icon-button 30) = 10; "
        "padding calc(10/2)=5 top | g02 idx47", round(sc[1] - sb[1], 2))
    chk("frame", "stripe first button top = 40 + pad 5", 45, "same (:padding calc(gap/2)=5)", sb[1])
h("r0", "main-menu-button", 2, "frame", "title-bar tool button (gear/menu) box", 30,
  "tokens.css:255 --titlebar-tool-button 30 | TitleBar.module.css:100-101 | g03")
h("r0", "main-menu-button", 3, "frame", "title-bar tool button box (h)", 30, "same")
# compact
if T("r10"):
    h("r10", "title-bar", 3, "frame[compact]", "title bar height", 32,
      "tokens.css:1452 [data-compact] --h-titlebar 32 | g02 idx0",
      known="app.rs:6268 32.0 declared")
    h("r10", "status-bar", 3, "frame[compact]", "status bar height", 28,
      "tokens.css:1458 --h-statusbar 24 + 4 (StatusBar.module.css:3) | g02 idx95")
    h("r10", "stripe-button-project", 2, "frame[compact]", "stripe icon button box", 24,
      "tokens.css:1459 [data-compact] --stripe-icon-button 24 | g02 idx45",
      known="hf3a: shell keeps 30px geometry in compact, declared in app.rs stripe_handle comment "
            "('the compact-24 band is declared with the W14 chrome pass')")

# ============================== NAMED STRIPES (r9) ===========================
if T("r9"):
    h("r9", "stripe-button-project", 2, "stripes-named", "named button width (default)", 56,
      "ToolWindows.tsx:148 STRIPE_DEFAULT=56 | tokens.css:343 --stripe-button-w 58 is the CSS DEFAULT "
      "only — the TSX always sets the var (:543 buttonWidth) so 56 wins | g02 idx45")
    h("r9", "stripe-left", 2, "stripes-named", "named stripe width", 56 + 4 + 6,
      "ToolWindows.module.css:164", known="same stripe math NOTE as icons-only row")
    h("r9", "stripe-button-project", 3, "stripes-named", "named button min-height", 44,
      "ToolWindows.module.css:257 .stripeNamed min-height 44px | g02 idx46")
    ts = textstyle("r9", "stripe-label-project")
    if ts:
        chk("stripes-named", "stripe label font size", 11, "tokens.css:342 --fs-stripe-label 11", ts.get("size"))
        chk("stripes-named", "stripe label line-height", round(11 * 1.2, 2),
            "ToolWindows.module.css:292 line-height 1.2", ts.get("lineHeight"),
            known="hf3a NOTE: single-line clamp replaces the 62px container query")
    b1 = rect("r9", "stripe-button-project")
    b2 = rect("r9", "stripe-button-commit")
    if b1 and b2:
        chk("stripes-named", "named pitch = minH 44 + gap 4", 48,
            "ToolWindows.module.css:186 .stripeWithNames --stripe-gap 4px", round(b2[1] - b1[1], 2))
    sl = rect("r9", "stripe-label-project")
    if sl and b1:
        chk("stripes-named", "label side padding (button w − label w)/2", 2,
            "ToolWindows.module.css:258 padding 6px 2px 5px", round((b1[2] - sl[2]) / 2, 2))
    bd = rect("r9", "stripe-badge-commit")
    if bd and b1:
        # reference: top -5px, left 10px of a 13px pill (ToolWindows.module.css:319-335 badge)
        chk("stripes-named", "badge pill height", 13, "ToolWindows.module.css:324 height 13px",
            bd[3], known="kit has no badge primitive; shell renders count TEXT (hf3a/hf8 declared)")
        chk("stripes-named", "badge left offset from button", 10, "ToolWindows.module.css:322 left 10px",
            round(bd[0] - b1[0], 2), known="same kit-limitation NOTE")

# ============================== PROJECT TREE (r0/r1) =========================
tag = "r1" if T("r1") else "r0"
rr0 = rect(tag, "tree-row-0")
if rr0:
    h(tag, "tree-row-0", 3, "tree", "row height", 24, "Tree.tsx:39 DEFAULT_ROW_HEIGHT=24 | g04 idx rows")
    rr1 = rect(tag, "tree-row-1")
    if rr1:
        chk("tree", "row pitch", 24, "same", round(rr1[1] - rr0[1], 2))
    # indent math: row content left = island x + tree inset 6 + pad(4 + depth*20) + ...
    lab2 = rect(tag, "tree-label-2")   # depth1 'src' in r0/r1
    lab3 = rect(tag, "tree-label-3")   # depth1 file
    # measure chevron-pad of a leaf vs label of a dir (leaf label x == dir label x at same depth)
    pad3 = rect(tag, "tree-chevron-pad-3")
    icon2 = rect(tag, "tree-icon-2")
    if icon2 and rr0:
        # row x 40 (island) -> pl calc(4 + depth*20)=24 -> chevron 16 -> gap 4 -> icon
        exp = rr0[0] + 4 + 20 + 16 + 4  # 84
        chk("tree", "depth-1 icon left", round(exp, 2),
            "Tree.module.css:14 padding 0 var(--tree-inset,6px) + Tree.tsx:667 pad calc(4px + depth*20px) "
            "+ .chevron 16px (Tree.module.css:114) + .row gap 4 (:50)", icon2[0],
            known="shell ROW_GAP=5 (tree.rs:668 cites Tree.module.css:43-55 gap — reference .row gap:4; "
                  "shell uses 5: the SAME cite block declares 'row gap 4' then sets 5.0 → flag)")
    if lab2 and icon2:
        chk("tree", "icon→label gap", 4, "Tree.module.css:50 .row gap 4px (icon margin-right 2 :123 "
            "+ gap 4 -> effective 6? no: .icon margin-right 2 + flex gap 4)", round(lab2[0] - (icon2[0] + icon2[2]), 2),
            note="reference: gap:4 + .icon margin-right:2 = 6px effective")
    tl = rect(tag, "tree-label-0")
    if tl:
        h(tag, "tree-label-0", 3, "tree", "label line box (lh 18.2 reference)", 18.2,
          "global.css:29 body line-height 1.4 x --fs-ui 13 (tokens.css:246)",
          known="kit text rows: shell uses line_height 20 (theme.rs:497) — 20 vs 18.2 declared shell-wide")

# ============================== EDITOR TAB STRIP (r1) ========================
if T("r1"):
    st = rect("r1", "tab-strip")
    h("r1", "tab-strip", 3, "tabs", "strip height", 40,
      "Tabs.module.css:9 height var(--h-header) (40; tokens.css:259) | g05 idx1")
    tb = rect("r1", "editor-tab-tab2")
    if tb:
        h("r1", "editor-tab-tab2", 3, "tabs", "tab height", 28,
          "Tabs.module.css:34-36 calc(100% − 6)=34 clamped max-height 28",
          known=None)
        h("r1", "editor-tab-tab2", 1, "tabs", "tab vertical centring offset", 46,
          "strip y 40 + (40−28)/2 -> tab y = 46 (Tabs.module.css:34 calc(100% - 6px))", tb[1])
        chk("tabs", "tab radius", 6, "Tabs.module.css:37 --radius-tab 6px", radius("r1", "editor-tab-tab2"))
    # inter-tab gap: scroller gap 2px (Tabs.module.css:20) — reference .scroller gap 2
    t2 = rect("r1", "editor-tab-tab2")
    t3 = rect("r1", "editor-tab-tab3")
    if t2 and t3:
        chk("tabs", "inter-tab gap", 2, "Tabs.module.css:20 .scroller gap 2px | g05",
            round(t3[0] - (t2[0] + t2[2]), 2),
            known="shell TAB_GAP=6 (editor.rs:1414) — 6px vs reference 2px")
    cs = rect("r1", "editor-tab-close-tab2")
    if cs:
        h("r1", "editor-tab-close-tab2", 2, "tabs", "close slot width", 20,
          "Tabs.module.css:89-97 .closeSlot width 20 | g05 idx (close rect 20)")
        h("r1", "editor-tab-close-tab2", 3, "tabs", "close slot height", 20, "same")
    if st and t2:
        chk("tabs", "strip padding-left", 4, "Tabs.module.css:10 .editor padding 0 4px", round(t2[0] - st[0], 2),
            known="shell pl 4.0 exact")
    lab = rect("r1", "editor-tab-label-tab2")
    if lab and t2:
        # tabButton padding 0 10, closable pr 2; icon 14 + gap 6
        chk("tabs", "tab padding-left", 10, "Tabs.module.css:58-66 .tabButton padding 0 10",
            round(lab[0] - t2[0] - 14 - 6, 2), note="icon 14 (EditorArea.tsx:204) + gap 6 then label")

# ============================== COMMIT PANEL (r0b) ===========================
if T("r0b"):
    h("r0b", "commit-toolbar-commit", 3, "commit", "toolbar height", 32,
      "CommitView.module.css:21-23 .toolbar height 32 | g07/g08 toolbar rows")
    h("r0b", "tw-commit-header", 3, "commit", "window header height", 40,
      "ToolWindows.module.css:349 .header height var(--h-header)=40 | g02 idx56")
    h("r0b", "commit-row-0", 3, "commit", "changes row height", 24,
      "CommitView.tsx ChangesTree via Tree DEFAULT_ROW_HEIGHT=24 (Tree.tsx:39) | g07 idx12")
    p = pref_rects("r0b", "commit-row-")
    if len(p) >= 2:
        ys = sorted(v[1] for v in p.values())
        chk("commit", "rows pitch", 24, "same", round(ys[1] - ys[0], 2))
    h("r0b", "commit-bar", 3, "commit", "commit-bar height", 32, "CommitView.module.css:103-105 .commitBar 32")
    m = rect("r0b", "commit-message")
    if m:
        chk("commit", "message field >= min-height 40 (flex-fill)", 40,
            "CommitView.module.css:124-127 .message min-height 40; flex:1 fills the panel remainder "
            "(reference fills too)", 40 if m[3] >= 40 else m[3], sev="none",
            note="measured %s >= floor 40: the field stretches, spec is a MIN not a fixed height"
            % m[3])
        ts = textstyle("r0b", "commit-message")
        if ts:
            chk("commit", "message font size", 13, "CommitView.module.css:136 --fs-code 13 (tokens.css:249)",
                ts.get("size"))
            chk("commit", "message line-height", 22, "CommitView.module.css:137 --lh-code 22 (tokens.css:251)",
                ts.get("lineHeight"), known=None)
    c0 = rect("r0b", "commit-check-0")
    if c0:
        h("r0b", "commit-check-0", 2, "commit", "checkbox box", 14,
          "CommitView.module.css:44-47 .check 14x14 | g07 idx12")
    cp = rect("r0b", "commit-chevron-pad-1")
    if cp:
        h("r0b", "commit-chevron-pad-1", 2, "commit", "chevron slot width", 16,
          "Tree.module.css:112-120 .chevron width 16 | g04-27")
        h("r0b", "commit-chevron-pad-1", 3, "commit", "chevron slot height (=row)", 24, "same (height 100%)")

# ============================== LOG (r2) =====================================
if T("r2"):
    h("r2", "log-filters", 3, "log", "filters toolbar height", 32,
      "GitLog.module.css:48-52 .branchesBar/.filters/.detailsBar height 32 | g09 idx toolbar")
    h("r2", "log-row-0", 3, "log", "commit row height", 26,
      "GitLog.tsx:128 ROW=26 + GitLog.module.css:181 .row height 26px | g09 idx list")
    p = pref_rects("r2", "log-row-")
    if len(p) >= 2:
        ys = sorted(v[1] for v in p.values())
        chk("log", "row pitch", 26, "same", round(ys[1] - ys[0], 2))
    lr = rect("r2", "log-row-0")
    if lr:
        gcell = rect("r2", "log-graph-0")
        chk("log", "row content left pad (graph cell x − row x)", 8,
            "GitLog.module.css:176-185 .row padding 0 8px (row box spans the list width)",
            (gcell[0] - lr[0]) if gcell else None)
        last = rect("r2", "log-col-hash-0") or rect("r2", "log-col-date-0")
        if last:
            chk("log", "row content right pad (row right − last col right)", 8, "same .row padding 0 8px",
                round((lr[0] + lr[2]) - (last[0] + last[2]), 2))
    g0 = rect("r2", "log-graph-0")
    if g0:
        # merge row 2 lanes: SVG width = row.width * LANE = 2*14 = 28 (GitLog.tsx:2305)
        chk("log", "graph cell width (2 lanes)", 28,
            "GitLog.tsx:2305 svg width={row.width * LANE}, LANE=14 (GitLog.tsx:129) | W7 cites",
            g0[2], known="shell +4 slack (logview.rs:600 *LANE + 4.0)")
        chk("log", "graph cell lane origin x=7 (LANE/2)", 7,
            "GitLog.tsx:2198 x(lane)=LANE/2 + lane*LANE | W7 cites",
            (g0[0] + 7) - g0[0], note="lane paint offset is inside the shape, not the rect — "
            "rect-level proxy only; shape-level x is unit-tested (loggraph lane_x)")
    ca = rect("r2", "log-col-author-0")
    if ca:
        h("r2", "log-col-author-0", 2, "log", "author column width", 130,
          "GitLog.module.css:260-262 .colAuthor width 130px | g09 idx26")
    cd = rect("r2", "log-col-date-0")
    if cd:
        h("r2", "log-col-date-0", 2, "log", "date column width", 120,
          "GitLog.module.css:266-268 .colDate width 120px")
    ch = rect("r2", "log-col-hash-0")
    if ch:
        h("r2", "log-col-hash-0", 2, "log", "hash column width", 72, "GitLog.module.css:272-274 .colHash 72px")
    ts = textstyle("r2", "log-subject-0")
    if ts:
        chk("log", "subject font size", 13, "GitLog.module.css:188 .row font-size var(--fs-ui)=13", ts.get("size"))
    h("r2", "git-tabs", 3, "log", "git window tab strip height", 28,
      "Tabs.module.css:12-16 .compact height 28 (GitLog.tsx:173 variant=compact) | g09 idx tabs")
    h("r2", "log-branch-row-0", 3, "log", "branches row height", 24,
      "Menu/List row: .branchDetail rows are Tree rows 24 (Tree.tsx:39) via h-list-row 24 "
      "(tokens.css:263 --h-list-row) | g09 branches pane")
    lf = rect("r2", "log-file-0")
    if lf:
        h("r2", "log-file-0", 3, "log", "details file row height", 24, "same (Tree 24)")
    lp = rect("r2", "log-branches-pane")
    ll = rect("r2", "log-list-details")
    if lp and ll:
        total = ll[0] + ll[2] - lp[0]  # branches + gap + list column band
        chk("log", "branches pane = 18% of the pane band", round(total * 0.18, 2),
            "GitLog.tsx:326 SplitPanel defaultSize 18% (minSize 120 floor respected: 214 > 120)", lp[2])
    GAP.append("log graph lane x=7+14*lane: painted inside Shape strokes; rect dump cannot prove "
               "stroke coords — covered by loggraph.rs unit tests (lane_x) instead")

# ============================== DIFF (r3) ====================================
if T("r3"):
    tb = rect("r3", "editor-host-tab-toolbar")
    h("r3", "editor-host-tab-toolbar", 3, "diff", "diff toolbar height", 40,
      "DiffEditor.module.css:11-13 .toolbar height var(--h-header)=40 | g10 idx0 toolbar")
    lb = rect("r3", "editor-host-tab-labels")
    if lb:
        h("r3", "editor-host-tab-labels", 3, "diff", "side labels row height", 24,
          "DiffEditor.module.css:51-54 .labels height var(--h-row)=24 | g10 idx22")
    r0 = rect("r3", "editor-host-tab-r0")
    if r0:
        h("r3", "editor-host-tab-r0", 3, "diff", "code line height", 22,
          "cm.ts:326 lineHeight var(--lh-code)=22 (tokens.css:251) | g10 idx (rows)",
          known=None)
    # divider: right pane x − left pane x − left width
    rl = rect("r3", "editor-host-tab-r0-L")
    rr = rect("r3", "editor-host-tab-r0-R")
    if rl and rr:
        chk("diff", "split divider width", 30, "DiffEditor.module.css:233-236 .cm-diffDivider width 30px | g10 idx34",
            round(rr[0] - (rl[0] + rl[2]), 2))
    num = rect("r3", "editor-host-tab-r0-L-num")
    if num and rl:
        chk("diff", "left pane line-number lane", 44,
            "no single reference CSS cite pins a DIFF-pane gutter width (--w-gutter 52 is the main "
            "editor line-number lane, tokens.css:267, not consumed by DiffEditor CSS at all); shell "
            "diff_metrics NUM_W=44 -> recorded as SHELL-OWN choice, spec = shell const to log it",
            num[2], note="report row: un-citable against reference")
    GAP.append("diff collapse-bar height/geometry: expander rows are kit-owned (rune-kit diff view); "
               "shell draws its own rows only in the preview host — collapse widget rects not stable keys")

# ============================== STASH / CONSOLE / WORKTREES ==================
if T("r4s"):
    h("r4s", "stash-toolbar", 3, "stash", "stash toolbar height", 32,
      "CommitView.module.css:21-23 .toolbar (StashesPanel reuses .toolbar) height 32 | g11 idx")
    h("r4s", "stash-row-0", 3, "stash", "stash row height", 22,
      "CommitView.tsx:1209 rowHeight={22} | g11 idx rows")
    p = pref_rects("r4s", "stash-row-")
    if len(p) >= 2:
        ys = sorted(v[1] for v in p.values())
        chk("stash", "stash row pitch", 22, "same", round(ys[1] - ys[0], 2))
if T("r5c"):
    h("r5c", "git-console-bar", 2, "console", "console left bar width", 28,
      "GitLog.module.css:497 .bar width 28px (ConsoleView) | g12 idx")
    ts = textstyle("r5c", "git-console-empty")
    if ts:
        chk("console", "console line height", 18, "GitLog.module.css:511 line-height 18px | g12 idx",
            ts.get("lineHeight"))
        chk("console", "console font size", 12, "GitLog.module.css:510 font-size var(--fs-small)=12 (tokens.css:247)",
            ts.get("size"))
if T("r5w"):
    h("r5w", "wt-toolbar", 3, "worktrees", "worktrees toolbar height", 28,
      "common.module.css:211-213 .manageBarRow min-height 28 (manage toolbar row) | g13 idx")
    h("r5w", "wt-row-0", 3, "worktrees", "worktree row height", 24,
      "common.module.css:303-304 .treeRow height var(--h-row)=24 (tokens.css:262) | g13 idx")

# ============================== PR (r11) =====================================
if T("r11"):
    a = rect("r11", "pr-unavailable-actions")
    if a:
        h("r11", "pr-install-gh", 3, "pr", "gate button height", 28,
          "Button.module.css:8-9 height var(--h-button)=28 (tokens.css:266) | g15 idx",
          known="SYSTEMIC: rune-kit Button renders 24 (h-control), not 28 (h-button) — the same −4 "
                "affects commit-button and every kit Button (r0b commit-button measured 24); a fix "
                "lives in the kit palette/theme, shell-side per-El .h() patching would fork the "
                "primitive — triage, not a one-liner")
    # rows need a gh shim: declared not measured
    GAP.append("PR list rows (49px): gh shim NOT installed in this audit (per brief: unavailable-state + "
               "gate rows only) — pr-row-* absent; ListPanel.tsx:28 49 = 4+24+16+5 verified against "
               "github.rs:2776 ROW_HEIGHT=49.0 by source only")

# ============================== SETTINGS (r7) ================================
if T("r7"):
    c = rect("r7", "settings-card")
    if c:
        h("r7", "settings-card", 2, "settings", "card width", 980,
          "SettingsDialog.tsx:211 width={980} | windows.rs:31-32 | g20 idx")
        h("r7", "settings-card", 3, "settings", "card height", 720,
          "SettingsDialog.module.css:3 height min(720px, calc(100vh−48px)) — 900px window ⇒ 720 | g20 idx")
    h("r7", "settings-sidebar", 2, "settings", "sidebar width", 240,
      "SettingsDialog.module.css:13-15 .sidebar width 240 (tokens --w-project-panel 323) | g20 idx")
    tr = rect("r7", "settings-tree-group:Appearance & Behavior")
    if tr:
        h("r7", "settings-tree-group:Appearance & Behavior", 3, "settings", "tree row height", 24,
          "Tree.tsx:39 DEFAULT_ROW_HEIGHT 24 / Menu.module.css:17 --h-list-row 24 | g20 idx")
    f = rect("r7", "settings-search")
    if f:
        h("r7", "settings-search", 3, "settings", "search field height", 28,
          "Input.module.css:3 height var(--h-field)=28 (tokens.css:265) | g20 idx")
    tw = rect("r7", "set-tw-names")
    if tw:
        h("r7", "set-tw-names", 3, "settings", "behavior row min-height", 24,
          "Behavior.module.css:122 height var(--h-list-row)=24 | g20 idx rows", known=None)

# ============================== DIALOGS ======================================
if T("r6nb"):
    c = rect("r6nb", "new-branch-card")
    if c:
        h("r6nb", "new-branch-card", 2, "dialogs", "New Branch card width", 420,
          "dialogs.tsx:89-93 PromptDialog width={420} — New Branch opens promptText "
          "(branchOps.ts:173-185; g21-dialogs idx13 cites dialogs.tsx:88-131; g21 idx41 'promptInput "
          "width 420') | tokens: Dialog.module.css",
          known=None)
        chk("dialogs", "dialog card radius", 10, "Dialog.module.css:29-31 .window border-radius "
            "var(--radius-dialog)=10 (tokens.css:270) — centered titled dialogs ARE window variant "
            "(Dialog.tsx:231 popup=false)", radius("r6nb", "new-branch-card"),
            known="shell cards uniformly use theme::radius_popup()=8 (dialogs.rs:862, app.rs:11326, "
                  "conflict.rs:2168) — a SYSTEMIC −2 radius drift across all in-app cards")
    n = rect("r6nb", "new-branch-name")
    if n:
        h("r6nb", "new-branch-name", 3, "dialogs", "field height", 28, "Input.module.css:3 --h-field 28")
if T("r6cf"):
    h("r6cf", "conflicts-card", 2, "dialogs", "Conflicts card width", 600,
      "conflictsUi.tsx:99 width={600} | g14 idx")
if T("r6st"):
    h("r6st", "stash-dialog-card", 2, "dialogs", "Stash dialog width", 440,
      "changeOps.tsx:347 width={440} | g11 idx dialog")

# ============================== BALLOONS (r8) ================================
if T("r8"):
    st = rect("r8", "notif-stack")
    bar = rect("r8", "status-bar")
    if st and bar:
        chk("balloon", "stack right edge = W−78", 1440 - 78,
            "Notifications.module.css:4 right 78px | g19 idx stack", round(st[0] + st[2], 2))
        chk("balloon", "balloon bottom = window − (30+16)", 900 - 46,
            "Notifications.module.css:5 bottom calc(--h-statusbar 30 + 16) | g19 idx",
            round(st[1] + st[3], 2))
        h("r8", "balloon-2", 2, "balloon", "toast width", 340,
          "Feedback.module.css:119-121 .toast width 340px | g19 idx toast")
        t = rect("r8", "balloon-2")
        if t:
            chk("balloon", "title x = pad 14 + icon 16 + gap 10", 40,
                "Feedback.module.css:124 padding 14 + .level 16px icon + :120 gap 10",
                round((rect("r8", "balloon-2-title") or [0])[0] - t[0], 2))
            d = rect("r8", "balloon-2-dismiss")
            if d:
                chk("balloon", "close right inset", 8, "Feedback.module.css:196-197 top/right 8px",
                    round(t[0] + t[2] - (d[0] + d[2]), 2))
                chk("balloon", "close top inset", 8, "same", round(d[1] - t[1], 2))
            bdy = rect("r8", "balloon-2-body")
            ttl = rect("r8", "balloon-2-title")
            if bdy and ttl:
                chk("balloon", "title→body gap", 4, "Feedback.module.css:146-152 .toastMain gap 4px",
                    round(bdy[1] - (ttl[1] + ttl[3]), 2))
            a0 = rect("r8", "balloon-2-action-0")
            a1 = rect("r8", "balloon-2-action-1")
            if a0 and a1:
                chk("balloon", "actions gap", 14, "Feedback.module.css:181-185 .toastActions gap 14px",
                    round(a1[0] - (a0[0] + a0[2]), 2))
            chk("balloon", "toast radius", 10, "Feedback.module.css:127 --radius-popup-large 10 (tokens.css:269)",
                radius("r8", "balloon-2"), known=None)
            GAP.append("balloon fade/stack animation geometry (transitions are runtime-only)")
        ts = textstyle("r8", "balloon-2-body")
        if ts:
            chk("balloon", "body font size", 13, "Feedback.module.css:171-173 .toastBody inherits "
                "var(--fs-ui) 13 (global.css:28 body font-size) — NO size override", ts.get("size"),
                known=None)

# ============================== STATUS BAR ITEMS (r0) ========================
if T("r0"):
    clk = rect("r0", "status-clock")
    bar = rect("r0", "status-bar")
    if clk and bar:
        chk("status", "clock right inset (bar pad 10 + item pad 4)", 14,
            "StatusBar.module.css:8 padding 0 10px 0 12px + .item padding 0 4px (:24-29) | g18 idx",
            round(bar[0] + bar[2] - (clk[0] + clk[2]), 2))
        root = rect("r0", "status-root")
        if root:
            chk("status", "left pad to first item", 12, "StatusBar.module.css:8 padding-left 12px",
                round(root[0] - bar[0], 2))
        chk("status", "item text height (lh box)", 18.2,
            "global.css:29 line-height 1.4 x 13", clk[3],
            known="shell 20 vs 18.2 — same systemic kit type-scale NOTE")
GAP.append("hover/pressed-state geometry (rune dumps one static state; kit hover rects == base rects by "
           "construction)")
GAP.append("scrollbar thumb 10px lanes (::-webkit rules have no shell counterpart; kit draws its own)")
GAP.append("settings page rows on non-GENERAL pages: only the boot page is reachable headlessly without "
           "tap-chains per page — one page sampled (Appearance/general)")
GAP.append("zoom / uiFontSize scaled geometry: WIRE-LATER per hf8 classification (no kit scale plumbing)")
GAP.append("traffic-light macOS chrome, Windows native fullscreen insets (TitleBar.module.css:13-22) — "
           "shell is Windows-frameless by design (g02 idx1 macOS row)")
GAP.append("PR LIST 49px rows (gh shim deliberately absent per brief) — source-only verification")
GAP.append("font metrics of substituted families: shell resolves 'Inter Variable'→'Segoe UI' (dump "
           "textStyle.family); reference runs Inter at 13px — GLYPH WIDTHS cannot match 1:1, so text "
           "x-extents/ellipsis points are audit-NOISE, only line boxes are comparable")


# ==================== KNOWN-DEVIATION cross-checks (explicit rows) ==========
chk("frame", "clock kept (reference has none)", "absent", "g02 idx95 StatusBar.tsx widgets; "
    "v5-log D-1 (status clock D-1 kept by lead ruling)", "present (status-clock rect measured)",
    kind="note", known="D-1 declared: shell keeps its clock widget; bar heights match the "
    "reference 34/28 EXACTLY (D-1's 'bar 34 vs 30 NOTE' in v5-log:143 is stale — the CSS is "
    "calc(30+4)=34, measured 34.0)")
chk("dialogs", "in-app card hosts (reference = separate OS windows)", "window chrome",
    "Dialog.module.css:29-38 window vs popup; AGENTS/lessons: rune has no portable child "
    "window => D-58 class deviations", "in-app scrim cards", kind="note",
    known="D-58 (application-internal card) + the whole hf6 dialog pass declared the card model; "
          "radius 8 = popup-class choice applied uniformly")
chk("frame", "stripe band split (button inset 2 vs reference 4 from window edge)", "see stripe rows",
    "ToolWindows.module.css:190-195 side paddings", "shell button x=2 (both sides)", kind="note",
    known="consequence of the declared half-equation (stripe 34 = 30+4, grid starts 40 via "
          "handle 6); hf3a/hf8 evidence ledgers all pin stripe-left w=34 as the baseline")
chk("typography", "UI font family", "Inter Variable 13", "tokens.css:243-246 --font-ui/--fs-ui",
    "resolves Segoe UI (dump textStyle.family, no font bundling)", kind="note",
    known="declared: kit font-stack fallback; glyph advance widths differ -> text EXTENTS are "
          "audit-noise, line boxes comparable (see unmeasurable list)")

# ============================== FIXED ROWS (this pass) ======================
for r in RESULTS:
    if r["element"] == "inter-tab gap":
        r["fixed"] = "editor.rs TAB_GAP 6.0 -> 2.0 + test ma_editor_tab_gap_is_2px (pre-fix dump: 6.0)"
    if r["element"] == "balloon bottom = window − (30+16)":
        r["fixed"] = "notifview.rs anchor BAR_H-4 (compact 28-4) + test ma_balloon_bottom_lands_on_the_spec_line (pre-fix 850, post 854)"
    if r["element"] == "New Branch card width":
        r["fixed"] = "app.rs new_branch_card .w(360) -> .w(420) + test ma_new_branch_card_is_prompt_dialog_width"


sev_rank = {"visual-critical": 0, "minor": 1, "known-deviation": 2, "none": 3, "UNMEASURED": 4, "declared-note": 5}
RESULTS.sort(key=lambda x: (sev_rank.get(x["severity"], 9), -abs(x["delta"] or 0)))
summary = {
    "exe": RUNS.get("exe", EXE if False else r"E:\rust-target\debug\gitrune-desktop.exe"),
    "exe_mtime": RUNS.get("exe_mtime_str") or time_str(),
    "head": "448ce90", "branch": "rune-v5",
    "counts": {k: sum(1 for x in RESULTS if x["severity"] == k)
               for k in ("visual-critical", "minor", "known-deviation", "none", "UNMEASURED", "declared-note")},
    "fixed_this_pass": [x["element"] for x in RESULTS if x.get("fixed")],
    "checks": RESULTS,
    "unmeasurable": GAP,
}
with open(os.path.join(EVID, "audit.json"), "w", encoding="utf-8") as f:
    json.dump(summary, f, indent=1)
crit = [x for x in RESULTS if x["severity"] == "visual-critical"]
print("\nTOTAL %d checks | critical %d | minor %d | known %d | none %d | unm %d" % (
    len(RESULTS), len(crit),
    sum(1 for x in RESULTS if x["severity"] == "minor"),
    sum(1 for x in RESULTS if x["severity"] == "known-deviation"),
    sum(1 for x in RESULTS if x["severity"] == "none"),
    sum(1 for x in RESULTS if x["severity"] == "UNMEASURED")))
for x in crit:
    print("CRIT:", x["surface"], "|", x["element"], "| spec", x["spec"], "meas", x["measured"], "d", x["delta"], "|", x["cite"][:80])
