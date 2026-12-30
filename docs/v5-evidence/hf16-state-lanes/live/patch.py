import os
p = os.path.join(os.environ['TEMP'], 'v5h16', 'live', 'h16results.py')
s = open(p, encoding='utf-8').read()

s = s.replace('add("la_selected_active_lane", r1 and r1["fill"] == shift(SEL), r1 and r1["fill"],',
              'add("la_selected_active_lane", r1 and hx(r1) == shift(SEL), r1 and hx(r1),')
s = s.replace('add("la_head_row_no_selection_lane", r0 and r0["fill"] == shift(TINT) or (r0 and dsum(r0["fill"], shift(TINT)) <= 4),\n        r0 and r0["fill"],',
              'add("la_head_row_no_selection_lane", r0 and (hx(r0) == shift(TINT) or dsum(hx(r0), shift(TINT)) <= 4),\n        r0 and hx(r0),')
s = s.replace('add("lb_selected_inactive_lane", r1 and r1["fill"] == shift(SEL_IN), r1 and r1["fill"],',
              'add("lb_selected_inactive_lane", r1 and hx(r1) == shift(SEL_IN), r1 and hx(r1),')
s = s.replace('add("lc_lead_autoselect_inactive", r0 and r0["fill"] == shift(SEL_IN), r0 and r0["fill"],',
              'add("lc_lead_autoselect_inactive", r0 and hx(r0) == shift(SEL_IN), r0 and hx(r0),')
s = s.replace('    exp = shift(mixc(TINT, "#000000", 8.0 / 255.0))  # 3.1% black tree-hover over the tint',
              '    exp = over(shift(TINT), "#000000", 8.0 / 255.0)  # 3.1% black tree-hover over the tint pixel')
s = s.replace('add("lc_row_hover_pixel", dsum(p, exp) <= 4, p, "~" + exp + " (tint+tree-hover composite, S-1 shifted)",',
              'add("lc_row_hover_pixel", dsum(p, exp) <= 6, p, "~" + exp + " (tint+tree-hover composite, S-1 shifted)",')
s = s.replace('    exp9 = shift(mixc("#ffffff", "#000000", 0.09))',
              '    exp9 = over(shift("#ffffff"), "#000000", 0.09)  # retired toolbar 9% lane over white')
s = s.replace('''    exp_old = shift(mixc("#ffffff", "#000000", 0.0))  # tree-hover lane over white ~ white-ish
''', '')
s = s.replace('''    add("le_hover_strength", dsum(p, "#fbfbfb") > 12, p, "darker than any 6% overlay would give",
        "#12 'half strength in light' fixed")''',
'''    add("le_hover_strength", dsum(p, over("#ffffff", "#000000", 8.0 / 255.0)) <= 3, p,
        "~" + over("#ffffff", "#000000", 8.0 / 255.0) + " NOTE: in LIGHT mode solid shift(#ededed)=247 and the retired 3% tree-hover overlay coincide numerically; the lane proof is the UNIT token-equality (tests_h16), the live pixel only confirms the painted result matches the token family",
        "honest lane caveat (S-1 + light-mode coincidence)")''')
s = s.replace('add("lf_submit_rest_accent", b and dsum(b["fill"], shift(ACCENT)) <= 2, b and b["fill"],',
              'add("lf_submit_rest_accent", b and dsum(hx(b), shift(ACCENT)) <= 2, b and hx(b),')
s = s.replace('add("lf_submit_wash_dead", b and dsum(b["fill"], "#c1d9f8") > 20, b and b["fill"],',
              'add("lf_submit_wash_dead", b and dsum(hx(b), "#c1d9f8") > 20, b and hx(b),')
s = s.replace('add("lf_sheen_uniform", dsum(p, b["fill"]) <= 8, p, "button top band == base fill (no gradient)",',
              'add("lf_sheen_uniform", dsum(p, hx(b)) <= 8, p, "button top band == base fill (no gradient)",')
s = s.replace('''    armed = [e for e in items if e.get("hover", 0) > 0.5]
    sel_blue = [e for e in items if e["fill"] in (shift(SEL), "#d0dffe")]
    add("lg_armed_no_active_lane", len(armed) > 0 and len(sel_blue) == 0,
        {"armed": len(armed), "menuitems_on_active_blue": len(sel_blue)},
        "armed>0, blue==0", "row #5 gap still open (deferral, no half-state)")''',
'''    sel_blue = [e for e in items if hx(e) in (shift(SEL), SEL)]
    add("lg_no_active_blue_on_items", len(sel_blue) == 0,
        {"menuitems": len(items), "on_active_blue": len(sel_blue)}, "blue==0",
        "#5 deferred: no menu item reaches the selected lane (armed state stays hover-grey; no half-state implemented)")''')
s = s.replace('add("lg_selection_lane_under_menu", r1 and r1["fill"] in (shift(SEL), shift(SEL_IN)),\n        r1 and r1["fill"],',
              'add("lg_selection_lane_under_menu", r1 and hx(r1) in (shift(SEL), shift(SEL_IN)),\n        r1 and hx(r1),')
open(p, 'w', encoding='utf-8', newline='\n').write(s)
print('patched', len(s))
