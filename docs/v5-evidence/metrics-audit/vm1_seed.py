# metrics-audit seed: demo repos under %TEMP%\v5demo (copies of shop-h7; shop-h7 itself
# is NEVER mutated - other suites' baselines live there).
#  - shop-m12b : + merge commit (2+ graph lanes) and a dirty file (diff/commit surfaces)
#  - shop-m12s : + 2 stash entries (stash rows 22px)
#  - shop-m12c : left in an UNMERGED conflict state (conflicts card 600)
import os, shutil, subprocess, time

SRC = os.path.join(os.environ["TEMP"], "v5demo", "shop-h7")
DEMO = os.path.join(os.environ["TEMP"], "v5demo")
GIT = ["git", "-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]


def g(repo, *args, check=True):
    r = subprocess.run(GIT + ["-C", repo] + list(args), capture_output=True, text=True)
    if check:
        assert r.returncode == 0, "git %s -> %s / %s" % (list(args), r.stdout, r.stderr)
    return r.stdout


def w(path, txt):
    with open(path, "w", newline="\n", encoding="utf-8") as f:
        f.write(txt)


def mkcopy(name):
    dst = os.path.join(DEMO, name)
    if os.path.exists(dst):
        shutil.rmtree(dst, ignore_errors=True)
    shutil.copytree(SRC, dst)
    # start from the two committed base commits, drop shop-h7's dirty leftovers
    g(dst, "checkout", "-q", "--", ".")
    for junk in ("notes.txt", "src/nested/deep/newcomer.txt", ".gitrune"):
        p = os.path.join(dst, junk.replace("/", os.sep))
        if os.path.isdir(p):
            shutil.rmtree(p)
        elif os.path.exists(p):
            os.remove(p)
    g(dst, "checkout", "-q", "src/main.rs")
    return dst


def build():
    # ---- b: merge history -> lanes ----
    b = mkcopy("shop-m12b")
    g(b, "checkout", "-q", "-b", "feature")
    w(os.path.join(b, "src", "cart.rs"), "pub fn cart() { let sum = 1; }\n")
    w(os.path.join(b, "FEATURE.md"), "feature work\n")
    g(b, "add", "-A")
    g(b, "commit", "-q", "-m", "feature: cart total")
    g(b, "checkout", "-q", "main")
    w(os.path.join(b, "README.md"), "# shop v2\nline2\n")
    g(b, "add", "README.md")
    g(b, "commit", "-q", "-m", "docs: shop v2")
    g(b, "merge", "-q", "--no-ff", "-m", "Merge branch 'feature'", "feature")
    # dirty file for commit/diff surfaces
    w(os.path.join(b, "src", "main.rs"), "fn main() { call(); }\n")
    lanes = g(b, "log", "--graph", "--oneline", "-n", "8")
    assert "*" in lanes or "|" in lanes, lanes

    # ---- s: two stashes ----
    s = mkcopy("shop-m12s")
    w(os.path.join(s, "src", "main.rs"), "fn main() { one(); }\n")
    g(s, "add", "src/main.rs")
    g(s, "commit", "-q", "-m", "anchor for stash")
    w(os.path.join(s, "src", "main.rs"), "fn main() { dirty1(); }\n")
    g(s, "stash", "push", "-q", "-m", "first stash")
    w(os.path.join(s, "src", "cart.rs"), "pub fn cart() { dirty2(); }\n")
    g(s, "stash", "push", "-q", "-m", "second stash")
    assert len(g(s, "stash", "list").strip().splitlines()) == 2

    # ---- c: conflicted merge state ----
    c = mkcopy("shop-m12c")
    g(c, "checkout", "-q", "-b", "side")
    w(os.path.join(c, "src", "cart.rs"), "pub fn cart() { return 2; }\n")
    g(c, "add", "-A")
    g(c, "commit", "-q", "-m", "side edit")
    g(c, "checkout", "-q", "main")
    w(os.path.join(c, "src", "cart.rs"), "pub fn cart() { return 1; }\n")
    g(c, "add", "-A")
    g(c, "commit", "-q", "-m", "main edit")
    r = subprocess.run(GIT + ["-C", c, "merge", "--no-commit", "--no-ff", "side"], capture_output=True, text=True)
    porc = g(c, "status", "--porcelain")
    assert "UU" in porc, porc
    return {"m12b": b, "m12s": s, "m12c": c}


if __name__ == "__main__":
    paths = build()
    for k, p in paths.items():
        print(k, p, g(p, "log", "--oneline", "-n", "1").strip().split(" ")[0],
              "| stash:", len(g(p, "stash", "list").strip().splitlines()),
              "| porc:", len([x for x in g(p, "status", "--porcelain").splitlines() if x]))
    print("seeded", time.strftime("%H:%M:%S"))
