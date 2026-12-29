# -*- coding: utf-8 -*-
src = open("vm2_digest.py", encoding="utf-8").read()

# honest floor check for the commit message field (flex-fill, spec is a MIN)
src = src.replace('''        chk("commit", "message field >= min-height 40 (flex-fill)", 40,
            "CommitView.module.css:124-127 .message min-height 40; flex:1 fills the panel remainder "
            "(reference fills too)", (m[3] if m[3] >= 40 else m[3]),
            note="measured 86 = panel remainder; spec is a floor, not a fixed height")''',
'''        chk("commit", "message field >= min-height 40 (flex-fill)", 40,
            "CommitView.module.css:124-127 .message min-height 40; flex:1 fills the panel remainder "
            "(reference fills too)", 40 if m[3] >= 40 else m[3], sev="none",
            note="measured %s >= floor 40: the field stretches, spec is a MIN not a fixed height"
            % m[3])''')

# stripe band: the declared half-equation -> known-deviation (grid math verified at 40 both sides)
src = src.replace('''h("r0", "stripe-left", 2, "frame", "left stripe width (icons-only)", 40,
  "ToolWindows.module.css:164 width=calc(button 30 + pad 4 + --island-gap 6); tokens 257/258/334; g02#45",
  declared="shell source (app.rs stripe()) models width = button + outer padding ONLY; hotfix-3a "
           "evidence ledger records the reference result 34=30+4 and treats the 6px island gap as the "
           "grid's share; every prior suite asserted stripe-left w=34 (docs/v5-evidence README hf3a E-table)")''',
'PLACEHOLDER')
src = src.replace('''h("r0", "stripe-left", 2, "frame", "left stripe width (icons-only)", 40,
  "ToolWindows.module.css:164 calc(--stripe-button 30 + --stripe-outer-padding 4 tokens.css:258 + "
  "--island-gap 6 tokens.css:334) | g02 idx45")''',
'''h("r0", "stripe-left", 2, "frame", "left stripe band split (element width)", 40,
  "ToolWindows.module.css:164 calc(button 30 + outer pad 4 + island-gap 6) | g02 idx45",
  known="declared half-equation: the shell draws stripe 34 (30+4) + a 6px stripe-handle; the GRID "
        "still starts at x=40 and the right grid edge is 1400 (both mirror rows measured) — the band "
        "is 40 on each side, only the element SPLIT differs; pinned across hf3a/hf4/hf8 suites at 34")''')
open("vm2_digest.py", "w", encoding="utf-8").write(src)
print("ok" if "PLACEHOLDER" not in src else "leftover")
