import io, os, re, json

# Build btnrest_id.py from the archived driver (retargeted).
src = r"E:\AIProjects\gitrune\docs\v5-evidence\state-audit\drivers\btnrest.py"
s = io.open(src, encoding="utf-8").read()
s2 = s.replace('os.environ["TEMP"], "vstate"', 'os.environ["TEMP"], "v5h17a", "stateaudit", "out"')
assert s2 != s, "no retarget hit"
io.open(os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit", "btnrest_id.py"),
        "w", encoding="utf-8", newline="\n").write(s2)
print("btnretarget ok")

# Final artifact manifest for the handoff.
base = os.path.join(os.environ["TEMP"], "v5h17a")
want = ["cargo-test-lib-baseline.txt", "cargo-test-lib-final.txt", "cargo-check-all-targets.txt",
        "cargo-clippy-final.txt", "cargo-clippy-baseline.txt", "cargo-fmt-baseline.txt",
        "build-debug.txt", "build-release.txt", "results.json", "ab-compare.log",
        "h16results-id.log", "stateaudit-results.json", "stateaudit-verdict.log",
        "stateaudit-chain.log", "journey-j2.log", "journey-j2-pre.log",
        "before.exe", "before-release.exe", "diff-hf17a.txt", "diffstat-final.txt",
        "docadd.txt", "HANDOFF-h17a.md"]
man = []
for w in want:
    p = os.path.join(base, w)
    if os.path.exists(p):
        st = os.stat(p)
        man.append([w, st.st_size, round(st.st_mtime)])
    else:
        man.append([w, "MISSING", ""])
for r in json.load(io.open(os.path.join(base, "results.json"), encoding="utf-8"))["results"][:1]:
    pass
print(json.dumps(man, indent=0))
res = json.load(io.open(os.path.join(base, "results.json"), encoding="utf-8"))
print("A/B results.json: checks=%s failed=%s (incl %d REL rows)" % (
    res["checks"], res["failed"], sum(1 for c in res["results"] if c["check"].startswith("REL_"))))
