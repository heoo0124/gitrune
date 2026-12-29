# -*- coding: utf-8 -*-
src = open("vm2_digest.py", encoding="utf-8").read()
add = r"""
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

"""
marker = 'sev_rank = {"visual-critical"'
src = src.replace(marker, add + "\n" + marker)
src = src.replace('''def chk(surface, element, spec, cite, measured, sev=None, known=None, note=""):''',
'''def chk(surface, element, spec, cite, measured, sev=None, known=None, note="", kind="px"):''')
src = src.replace('''    if measured is None:
        d, s = None, "UNMEASURED"
    else:''',
'''    if kind == "note":
        RESULTS.append({"surface": surface, "element": element, "spec": spec, "cite": cite,
                        "shell": "", "measured": measured, "delta": None, "severity": "declared-note",
                        "kind": kind, "known": known or "", "note": note})
        return None
    if measured is None:
        d, s = None, "UNMEASURED"
    else:''')
src = src.replace('''    ROWS.append({"surface": surface''', '''    RESULTS.append({"surface": surface''') if "ROWS.append" not in src else src
src = src.replace('''sev_rank = {"visual-critical": 0, "minor": 1, "known-deviation": 2, "none": 3, "UNMEASURED": 4}''',
'''sev_rank = {"visual-critical": 0, "minor": 1, "known-deviation": 2, "none": 3, "UNMEASURED": 4, "declared-note": 5}''')
src = src.replace('''    "counts": {k: sum(1 for x in RESULTS if x["severity"] == k)
               for k in ("visual-critical", "minor", "known-deviation", "none", "UNMEASURED")},''',
'''    "counts": {k: sum(1 for x in RESULTS if x["severity"] == k)
               for k in ("visual-critical", "minor", "known-deviation", "none", "UNMEASURED", "declared-note")},
    "fixed_this_pass": [x["element"] for x in RESULTS if x.get("fixed")],''')
open("vm2_digest.py", "w", encoding="utf-8").write(src)
print("patched")
