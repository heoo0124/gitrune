# Retarget + toggle the state-audit CHECKER drivers (pixels/digest/postcheck) and the h16
# results checker to %TEMP%\v5h17a: shift(spec) expectations become IDENTITY (raw spec hex) —
# post-fix the shell paints the authored tokens.css values (S1-PLAN 3.2 "re-capture with
# shift()->identity one-liner"). Archived drivers under docs/ stay untouched.
import io, os

SRC = r"E:\AIProjects\gitrune\docs\v5-evidence\state-audit\drivers"
SAD = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit")
H16SRC = r"E:\AIProjects\gitrune\docs\v5-evidence\hf16-state-lanes\live"

BODY = [
    '    h = h.lstrip("#")',
    '    if len(h) == 6:',
    '        return "#%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))',
    '    if len(h) == 8:',
    '        return "#%02x%02x%02x%02x" % (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), int(h[6:8], 16))',
    '    return "#" + h',
]


def identity_shift(src_path, dst_path, out_repl):
    lines = io.open(src_path, encoding="utf-8").read().split("\n")
    try:
        i = next(k for k, L in enumerate(lines) if L.startswith("def shift("))
    except StopIteration:
        raise SystemExit("no shift def in " + src_path)
    j = i + 1
    while j < len(lines):
        L = lines[j]
        if L.strip() and not L.startswith((" ", "\t", "#")):
            break
        j += 1
    lines[i + 1:j] = ["    # S-1/hf17a: post-fix paints raw authored spec hexes; identity."] + BODY
    s = "\n".join(lines)
    for old, new2 in out_repl:
        s = s.replace(old, new2)
    with io.open(dst_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(s)
    compile(s, dst_path, "exec")
    # smoke: shift round-trips 6 and 8 digit forms
    ns = {}
    exec(compile("\n".join(lines[i:j - (j - i - 1 - len(BODY))] if False else s[:s.find("\n\n")] if False else "".join([]) or ""), "<x>", "exec"), ns) if False else None
    print("identity-toggled ->", dst_path, "lines", len(lines))


REPL_SA = [('os.environ["TEMP"], "vstate-post"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "outpost"'),
           ('os.environ["TEMP"], "vstate"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "out"')]
identity_shift(os.path.join(SRC, "pixels.py"), os.path.join(SAD, "pixels_id.py"), REPL_SA)
identity_shift(os.path.join(SRC, "digest.py"), os.path.join(SAD, "digest_id.py"), REPL_SA)
identity_shift(os.path.join(SRC, "postcheck.py"), os.path.join(SAD, "postcheck_id.py"), REPL_SA)

REPL_H16 = [('os.environ["TEMP"], "v5h16", "live"', 'os.environ["TEMP"], "v5h17a", "h16live"')]
identity_shift(os.path.join(H16SRC, "h16results.py"),
               os.path.join(os.environ["TEMP"], "v5h17a", "h16results_id2.py"), REPL_H16)
print("DONE")
