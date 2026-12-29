# -*- coding: utf-8 -*-
# Precise render-side Button census: split each file at its FIRST top-level #[cfg(test)] line.
import io, os, re
d = r"E:\AIProjects\gitrune\apps\desktop\src"
tot_r = tot_t = 0
for fn in sorted(os.listdir(d)):
    if not fn.endswith(".rs"):
        continue
    lines = io.open(os.path.join(d, fn), encoding="utf-8").read().splitlines()
    cut = None
    for i, ln in enumerate(lines):
        if re.match(r"^#\[cfg\(test\)\]\s*$", ln):
            cut = i
            break
    rend = test = 0
    for i, ln in enumerate(lines):
        for m in re.finditer(r"(?<!Icon)Button::new\(", ln):
            if cut is not None and i >= cut:
                test += 1
            else:
                rend += 1
    if rend or test:
        print("%-14s render=%-3d test=%-3d (cfg(test)@%s)" % (fn, rend, test, (cut or 0) + 1 if cut else "-"))
    tot_r += rend
    tot_t += test
print("TOTAL render-side kit Buttons:", tot_r, " test-side:", tot_t)
