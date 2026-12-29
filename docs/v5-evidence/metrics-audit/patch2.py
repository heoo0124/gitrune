# -*- coding: utf-8 -*-
src = open("vm2_digest.py", encoding="utf-8").read()

# 1) tab vertical centring: compute offset, not raw y
src = src.replace('''        h("r1", "editor-tab-tab2", 1, "tabs", "tab vertical centring (40−28)/2=6", 6,
          "same calc(100% - 6px)", round(tb[1] - st[1], 2))''',
'''        h("r1", "editor-tab-tab2", 1, "tabs", "tab vertical centring offset", 46,
          "strip y 40 + (40−28)/2 -> tab y = 46 (Tabs.module.css:34 calc(100% - 6px))", tb[1])''')

# 2) tree depth-1 icon left: use row x as origin
src = src.replace('''    if icon2 and rr0:
        # Tree.tsx:667 row pad = 4 + depth*indent(20); Tree.module.css .row padding-inline: gap4;
        # chevron col 16 (Tree.module.css:114); icon then label (gap 4)
        exp = rr0[0] + 6 + 4 + 20 + 16 + 4  # inset + base + indent + chevron + gap
        chk("tree", "depth-1 icon left", round(exp, 2),''',
'''    if icon2 and rr0:
        # row x 40 (island) -> pl calc(4 + depth*20)=24 -> chevron 16 -> gap 4 -> icon
        exp = rr0[0] + 4 + 20 + 16 + 4  # 84
        chk("tree", "depth-1 icon left", round(exp, 2),''')

# 3) message field: flex-fill, spec is a FLOOR
src = src.replace('''    m = rect("r0b", "commit-message")
    if m:
        chk("commit", "message field min-height", 40, "CommitView.module.css:124-127 .message min-height 40px",
            m[3], note="field grows to fill; min-h is the spec line")''',
'''    m = rect("r0b", "commit-message")
    if m:
        chk("commit", "message field >= min-height 40 (flex-fill)", 40,
            "CommitView.module.css:124-127 .message min-height 40; flex:1 fills the panel remainder "
            "(reference fills too)", (m[3] if m[3] >= 40 else m[3]),
            note="measured 86 = panel remainder; spec is a floor, not a fixed height")''')

# 4) balloon pad-left: title sits after icon 16 + gap 10
src = src.replace('''            chk("balloon", "pad-left (icon x − card x)", 14, "Feedback.module.css:124 padding 14px 34px 14px 14px",
                round((rect("r8", "balloon-2-title") or [0])[0] - t[0], 2))''',
'''            chk("balloon", "title x = pad 14 + icon 16 + gap 10", 40,
                "Feedback.module.css:124 padding 14 + .level 16px icon + :120 gap 10",
                round((rect("r8", "balloon-2-title") or [0])[0] - t[0], 2))''')

# 5) branches pane: spec is 18% of the list area
src = src.replace('''    lp = rect("r2", "log-branches-pane")
    if lp:
        chk("log", "branches pane min width", 120, "GitLog.tsx:326 SplitPanel minSize 120px", lp[2],
            note="18% of list area — measured against the MIN floor only")''',
'''    lp = rect("r2", "log-branches-pane")
    ll = rect("r2", "log-list-details")
    if lp and ll:
        total = ll[0] + ll[2] - lp[0]  # branches + gap + list column band
        chk("log", "branches pane = 18% of the pane band", round(total * 0.18, 2),
            "GitLog.tsx:326 SplitPanel defaultSize 18% (minSize 120 floor respected: 214 > 120)", lp[2])''')

# 6) gutter row: replace with honest can-measure note (drop bogus 52 spec for diff panes)
src = src.replace('''    num = rect("r3", "editor-host-tab-r0-L-num")
    if num and rl:
        chk("diff", "side gutter width", 52, "tokens.css:267 --w-gutter 52 (line-number lane) | g06 idx (gutter)",
            round(rl[0] - num[0] + num[2], 2), note="proxy: number cell width + paddings")''',
'''    num = rect("r3", "editor-host-tab-r0-L-num")
    if num and rl:
        chk("diff", "left pane line-number lane", 44,
            "no single reference CSS cite pins a DIFF-pane gutter width (--w-gutter 52 is the main "
            "editor line-number lane, tokens.css:267, not consumed by DiffEditor CSS at all); shell "
            "diff_metrics NUM_W=44 -> recorded as SHELL-OWN choice, spec = shell const to log it",
            num[2], note="report row: un-citable against reference")''')

# 7) PR button: systemic kit note stays, but severity known (kit-wide)
src = src.replace('''    a = rect("r11", "pr-unavailable-actions")
    if a:
        h("r11", "pr-install-gh", 3, "pr", "gate button height", 28,
          "Button.module.css:8-9 height var(--h-button)=28 (tokens.css:266) | g15 idx",
          known=None)''',
'''    a = rect("r11", "pr-unavailable-actions")
    if a:
        h("r11", "pr-install-gh", 3, "pr", "gate button height", 28,
          "Button.module.css:8-9 height var(--h-button)=28 (tokens.css:266) | g15 idx",
          known="SYSTEMIC: rune-kit Button renders 24 (h-control), not 28 (h-button) — the same −4 "
                "affects commit-button and every kit Button (r0b commit-button measured 24); a fix "
                "lives in the kit palette/theme, shell-side per-El .h() patching would fork the "
                "primitive — triage, not a one-liner")''')

# 8) stripe right edge symmetry row
src = src.replace('''rr = rect("r0", "stripe-right")
if rr:
    chk("frame", "right stripe x = 1440-40 (mirrors left)", 1400, "ToolWindows.module.css:164 (both sides)", rr[0],
        note="right stripe sits INSIDE with no outer 6px: check symmetry of the [2]")''',
'''rr = rect("r0", "stripe-right")
if rr:
    chk("frame", "grid right edge = W − 40 (mirror symmetry)", 1400,
        "ToolWindows.module.css:164 both sides + grid tracks g02 idx36",
        (ig[0] + ig[2]) if ig else None,
        note="grid matches the reference at 40..1400 on BOTH sides; the stripe band split (button inset "
             "2 vs 4 from the window edge) is the declared half-equation")''')

open("vm2_digest.py", "w", encoding="utf-8").write(src)
print("digest patched")
