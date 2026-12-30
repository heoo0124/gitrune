import io, os

src = r"E:\AIProjects\gitrune\docs\v5-evidence\state-audit\drivers\btnrest.py"
s = io.open(src, encoding="utf-8").read()
s2 = s.replace('os.environ["TEMP"], "vstate"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "out"')
assert s2 != s, "no retarget hit"
dst = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "btnrest_id.py")
io.open(dst, "w", encoding="utf-8", newline="\n").write(s2)
print("written", dst)
