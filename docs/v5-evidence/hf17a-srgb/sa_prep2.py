# Retarget + toggle the state-audit CHECKER drivers (pixels/digest/postcheck) and the h16
# results checker to %TEMP%\v5h17a: shift(spec) expectations become IDENTITY (raw spec hex) —
# post-fix the shell paints the authored tokens.css values (S1-PLAN 3.2 "re-capture with
# shift()->identity one-liner"). Archived drivers under docs/ stay untouched.
import io, os

SRC = r"E:\AIProjects\gitrune\docs\v5-evidence\state-audit\drivers"
SAD = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit")
H16SRC = r"E:\AIProjects\gitrune\docs\v5-evidence\hf16-state-lanes\live"


def identity_shift(src_path, dst_path, out_repl):
    s = io.open(src_path, encoding="utf-8").read()
    i = s.find("def shift(h):")
    assert i >= 0, "no shift def in " + src_path
    j = s.find("\ndef ", i + 1)
    if j < 0:
        j = len(s)
    sig = s[i:s.find("\n", i)]  # ends with ":" already
    doc = "    # S-1/hf17a: post-fix the shell paints the raw authored spec hexes; identity.\n"
    body = (
        '    h = h.lstrip("#")\n'
        '    if len(h) == 6:\n'
        '        return "#%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))\n'
        '    if len(h) == 8:\n'
        '        return "#%02x%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), int(h[6:8], 16))\n'
        '    return "#" + h\n')
    s = s[:i] + sig + "\n" + doc + body + s[j:]
    for old, new2 in out_repl:
        s = s.replace(old, new2)
    with io.open(dst_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(s)
    # smoke: compiles
    compile(s, dst_path, "exec")
    print("identity-toggled ->", dst_path)


# --- state-audit checkers: OUT -> v5h17a/stateaudit/out
REPL_SA = [('os.environ["TEMP"], "vstate-post"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "outpost"'),
           ('os.environ["TEMP"], "vstate"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "out"')]
identity_shift(os.path.join(SRC, "pixels.py"), os.path.join(SAD, "pixels_id.py"), REPL_SA)
identity_shift(os.path.join(SRC, "digest.py"), os.path.join(SAD, "digest_id.py"), REPL_SA)
identity_shift(os.path.join(SRC, "postcheck.py"), os.path.join(SAD, "postcheck_id.py"), REPL_SA)

# --- h16 results checker: OUT -> v5h17a/h16live
REPL_H16 = [('os.environ["TEMP"], "v5h16", "live"', 'os.environ["TEMP"], "v5h17a", "h16live"')]
identity_shift(os.path.join(H16SRC, "h16results.py"),
               os.path.join(os.environ["TEMP"], "v5h17a", "h16results_id.py"), REPL_H16)

# --- journey_j2 geometry spot: copy with BASE retargeted (never clobber the archived hf14 dir).
SRCJ = r"E:\AIProjects\gitrune\docs\v5-evidence\hf14-cheap-constants\journey_j2.py"
s = io.open(SRCJ, encoding="utf-8").read()
s2 = s.replace('os.path.join(os.environ["TEMP"], "v5h14", "jr")', 'os.path.join(os.environ["TEMP"], "v5h17a", "jr")')
assert s2 != s, "journey BASE retarget missed"
with io.open(os.path.join(os.environ["TEMP"], "v5h17a", "journey_j2_id.py"), "w", encoding="utf-8", newline="\n") as f:
    f.write(s2)
compile(s2, "journey_j2_id.py", "exec")
print("journey_j2 retargeted")
print("DONE")
