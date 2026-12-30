import io, os

REF = r"E:\AIProjects\gitrune"
KIT = r"E:\AIProjects\rune"
OUT = os.path.join(os.environ["TEMP"], "vedit")


def grab(base, path, lines):
    l = io.open(os.path.join(base, path), encoding="utf-8").read().splitlines()
    return [(n, l[n - 1] if n - 1 < len(l) else "??") for n in lines]


out = io.open(os.path.join(OUT, "oracle-cites-raw.txt"), "w", encoding="utf-8")
out.write("# V5 EDSTATE audit - ORACLE cites (raw lines, reference = same repo Tauri/React frontend).\n")
out.write("# tokens.css: Islands Dark :17-395, Islands Light :450-734, HC :735+, plugin fallbacks :994+.\n")
out.write("# NOTE post-hf17a: tokens enter the shell via rune::hex (decoded) so MEASURED pixels now read\n")
out.write("# spec hex directly (S-1 closed 9dad717/2518730); no gamma shift to compensate (unlike state-audit era).\n\n")

out.write("==== src/styles/tokens.css - editor/diff/console color tokens ====\n")
for n, ln in grab(REF, "src/styles/tokens.css", [37,58,70,71,79,80,85,86,87,89,90,91,93,94,95,96,169,170,171,172,173,174,175,177,178,179,180,181,182,187,189,190,193,194,195,199,200,376,378,379,380,395,396,451,457,464,478,490,498,504,505,506,507,508,509,510,511,512,513,573,574,575,576,577,578,579,581,582,583,584,585,586,591,593,594,604,605,705,707,708,709,743,749,762,771,784,785,786,787,788,789,790,791,792,793,851,852,853,854,855,856,858,859,860,861,862,864,867,869,870,880,881]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/editor/core/cm/theme.ts (CodeMirror theme rules) ====\n")
for n, ln in grab(REF, "src/editor/core/cm/theme.ts", [12,13,14,19,20,21,29,31,32,34,40,41,53,126,127,128,129,130,131,132,133,134,135,138,153,179,180,181,182,184,191,194,195,198,199,200,205,215,217,218,220,230,231,239,241,251,280,286,306,307,311,315]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/editor/core/cm/highlight.ts (tag -> --syn-* mapping) ====\n")
for n, ln in grab(REF, "src/editor/core/cm/highlight.ts", [2,22,34,49,51,55,56,57,67,69,79,80,85,94,95,96,97]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/features/vcs/cm.ts (diff viewer theme) ====\n")
for n, ln in grab(REF, "src/features/vcs/cm.ts", [44,46,49,61,64,65,66,69,94,129,184,185,229,318,319,330,332,334,336,337,338,339,343,347,348,349,350,351,352,353,360,361,365,366,374,375,376,377,385,386,387,388,389,390,391,392,395,396,416]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/features/vcs/GitLog.module.css (console block) ====\n")
for n, ln in grab(REF, "src/features/vcs/GitLog.module.css", [490,495,497,502,504,509,510,511,517,520,523,524,525,527,528,530,531,533,534]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/ui/LogPane.module.css (generic output pane) ====\n")
for n, ln in grab(REF, "src/ui/LogPane.module.css", [35,36,49,50,52,53]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/features/vcs/DiffEditor.module.css (diff chrome colors) ====\n")
for n, ln in grab(REF, "src/features/vcs/DiffEditor.module.css", [87,88,151,154,158,159,184,193,195,196,201,203,233,236,238,239,240,247,248,250,251,253,254,257,259,260,261,289,290,292,293]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== src/styles/global.css ::selection ====\n")
for n, ln in grab(REF, "src/styles/global.css", [164,165]):
    out.write(":%-4d %s\n" % (n, ln.strip()))

out.write("\n==== SHELL side anchors (apps/desktop/src, HEAD 78d5ddb pre-fix line numbers) ====\n")
for n, ln in grab(REF, "apps/desktop/src/app.rs", [9921,9963,9983,12945,12972,12977,13006,13017,13043,13051,13089,13097]):
    out.write("app.rs:%-6d %s\n" % (n, ln.strip()))
for n, ln in grab(REF, "apps/desktop/src/stash.rs", [569,614,660,668,669,670,671,672,684]):
    out.write("stash.rs:%-5d %s\n" % (n, ln.strip()))

out.write("\n==== KIT side (vendored rune @fe9b5cf checkout E:/AIProjects/rune) ====\n")
for n, ln in grab(KIT, "crates/rune-kit-core/src/tokens/kit/helpers.rs", [210,212,213,214]):
    out.write("kit helpers.rs:%-4d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-kit-core/src/code_editor/gutter.rs", [186,187,188,189,431,439,460,461]):
    out.write("kit gutter.rs:%-4d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-kit-core/src/code_editor/view.rs", [405,408,417,418,419,531,659,664]):
    out.write("kit view.rs:%-4d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-kit-core/src/code_editor/surface.rs", [331,583,589]):
    out.write("kit surface.rs:%-4d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-kit-core/src/code_editor/mod.rs", [348,354,360]):
    out.write("kit mod.rs:%-4d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-kit-core/src/code_editor/source.rs", [310,394]):
    out.write("kit source.rs:%-4d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-kit-core/src/syntax/theme.rs", [43,44,45,46,47,48,49,50,51,52,53,54,55,56,57,58,59,60,61,62,63,64,65,66,67,68,69,70,71]):
    out.write("kit syntax/theme.rs:%-3d %s\n" % (n, ln.strip()))
for n, ln in grab(KIT, "crates/rune-el/src/el/selection_style.rs", [11,23,29,40,47,48,97]):
    out.write("rune-el selection_style.rs:%-3d %s\n" % (n, ln.strip()))
out.close()
print("written", os.path.getsize(os.path.join(OUT, "oracle-cites-raw.txt")), "bytes")
