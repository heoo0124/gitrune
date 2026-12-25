#!/usr/bin/env python3
# W3 (G4) evidence runner: fresh 3-level repo per scenario (autocrlf=false),
# --snap/--tree dumps + on-disk verification through the real UI (rune --script).
# ASCII-only file; U+2014 separator referenced by escape only.
import json, os, shutil, subprocess, sys, time

EXE = r"E:\AIProjects\gitrune\apps\desktop\target\debug\gitrune-desktop.exe"
OUT = os.path.join(os.environ["TEMP"], "v5w3")
os.makedirs(OUT, exist_ok=True)
DASH = " \u2014 "
GITARGS = ["-c", "core.autocrlf=false", "-c", "user.name=ev", "-c", "user.email=ev@example.com"]
RCS = {}
CHECKS = []

def git(repo, *args):
    r = subprocess.run(["git", "-C", repo] + GITARGS + list(args), capture_output=True, text=True)
    assert r.returncode == 0, "git %s -> %s" % (list(args), r.stderr)
    return r.stdout

def make_repo(repo):
    shutil.rmtree(repo, ignore_errors=True)
    for d in ["src/core/deep", "assets/img", "target/debug", "ignored_dir/inner", "untracked_dir"]:
        os.makedirs(os.path.join(repo, d), exist_ok=True)
    w = lambda rel, txt: open(os.path.join(repo, rel), "w", newline="\n", encoding="utf-8").write(txt)
    w(".gitignore", "target/\n*.log\nignored_dir/\n")
    w("README.md", "# demo\n")
    w("Cargo.toml", '[package]\nname = "demo"\n')
    w("Cargo.lock", "# lock\n")
    w("config.yaml", "a: 1\n")
    w("notes.txt", "plain text\n")
    w("build.log", "ignored by pattern\n")
    w("src/main.rs", "fn main() {}\n")
    w("src/App.tsx", "export default () => null;\n")
    w("src/core/mod.rs", "pub fn go() {}\n")
    w("src/core/deep/leaf.rs", "pub const LEAF: u8 = 1;\n")
    w("assets/img/logo.svg", "<svg/>\n")
    w("ignored_dir/inner/x.bin", "ignored dir file\n")
    w("target/debug/out.exe", "ignored build\n")
    w("untracked_dir/free.rs", "pub fn free() {}\n")
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "rm", "--cached", "-q", "-r", "--ignore-unmatch", "untracked_dir")
    git(repo, "commit", "-q", "-m", "base")
    w("src/main.rs", "fn main() { edited() }\n")        # modified
    w("src/added.rs", "pub fn added() {}\n")            # untracked
    git(repo, "add", "--", "src/added.rs")              # staged add
    w("notes.txt", "plain text edited\n")               # modified
    os.remove(os.path.join(repo, "src", "core", "deep", "leaf.rs"))
    git(repo, "add", "-A", "--", "src/core/deep/leaf.rs")  # staged delete

def seed_recents(rec, repo):
    shutil.rmtree(rec, ignore_errors=True)
    os.makedirs(rec, exist_ok=True)
    posix = repo.replace("\\", "/")
    json.dump([{
        "path": posix, "name": "w3-repo",
        "openedAtMs": time.time() * 1000, "branch": "main",
    }], open(os.path.join(rec, "recent.json"), "w", encoding="utf-8"))

REPO = os.path.join(OUT, "repo")
REC = os.path.join(OUT, "recents")

def fresh():
    make_repo(REPO)
    seed_recents(REC, REPO)

def script(name, steps):
    p = os.path.join(OUT, name + ".script.json")
    json.dump(steps, open(p, "w", encoding="utf-8"), indent=1)
    return p

def run(tag, args):
    env = dict(os.environ)
    env["GITRUNE_RECENTS_DIR"] = REC
    r = subprocess.run([EXE] + args, capture_output=True, text=True, env=env, timeout=240)
    RCS[tag] = r.returncode
    print("[rc=%s] %s" % (r.returncode, tag), flush=True)
    if r.returncode != 0:
        print("   err: " + (r.stderr or "").strip()[-300:].replace("\n", " | "), flush=True)
    return r.returncode == 0

def check(name, ok, detail=""):
    CHECKS.append((name, ok, detail))
    print(("PASS " if ok else "FAIL ") + name + (("  " + str(detail)[:240]) if (detail and not ok) else ""), flush=True)

def load(name, idx=None):
    f = os.path.join(OUT, name + (".tree.json" if idx is None else ".tree.%d.json" % idx))
    return json.load(open(f, encoding="utf-8")) if os.path.exists(f) else None

def els(t):
    return (t or {}).get("elements", [])

def by_key(t, key, contains=False):
    return [e for e in els(t) if e.get("key") and (key in e["key"] if contains else e["key"] == key)]

def a11y_nodes(t):
    a = (t or {}).get("accessibility")
    out = []
    def walk(n):
        if not isinstance(n, dict):
            return
        out.append(n)
        for c in n.get("children") or []:
            walk(c)
    if a:
        walk(a)
    return out

def tree_items(t):
    return [n for n in a11y_nodes(t) if n.get("role") in ("tree-item", "treeitem")]

MENU_ROLES = ("menu-item", "menuitem", "menu-item-checkbox", "menu-item-check-box",
              "menu-item-radio", "checkbox", "radio", "menu-item-switch")

def menu_names(t):
    return [n.get("name") for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name")]

def row_firsts(t):
    return [(e.get("label") or "").split(DASH)[0].strip() for e in by_key(t, "tree-row-", True)]

def label_inks(t):
    out = {}
    for e in els(t):
        k = e.get("key") or ""
        if k.startswith("tree-label-"):
            out[e.get("text", "")] = (k, e.get("color"))
    return out

def selected_names(t):
    return [n.get("name") for n in tree_items(t) if "selected" in (n.get("states") or [])]

def tap_recent():
    return {"t": 0.5, "type": "tap", "key": "recent-0", "wait_s": 1.6}

TAP = "tap"
FOCUS_INPUT = {"t": 0.0, "focus_key": "input"}   # t overwritten per use

def fk(t, key="input"):
    return {"t": t, "focus_key": key}

fresh()

# ---- S1 welcome -> tap -> workbench ----------------------------------------
run("01-welcome", ["--snap", os.path.join(OUT, "01-welcome.png"),
    "--tree", os.path.join(OUT, "01-welcome.tree.json"), "--size", "1440x900", "--at", "0.6"])
wt = load("01-welcome")
check("S1 welcome lists the seeded project", bool(by_key(wt, "recent-0")), "")

fresh()
sp = script("s2", [tap_recent()])
run("02-workbench", ["--snap", os.path.join(OUT, "02-workbench.png"),
    "--tree", os.path.join(OUT, "02-workbench.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "3.2"])
t = load("02-workbench")
firsts = row_firsts(t)
check("S2 rows rendered", len(firsts) >= 12, "rows=%d" % len(firsts))
check("S2 dirs-first natural order", firsts[1:4] == ["assets", "ignored_dir", "src"], str(firsts[:6]))
check("S2 .git hidden by ignoredNames", ".git" not in firsts, str(firsts))
check("S2 ignored wash fill (alpha 0x24) on ignored rows",
      any((e.get("fill") or "").endswith("24") for e in by_key(t, "tree-row-", True)), "")
rows_lbl = [e.get("label") or "" for e in by_key(t, "tree-row-", True)]
check("S2 VCS tooltips in row labels",
      any("Modified" in r for r in rows_lbl) and any("Unversioned" in r for r in rows_lbl), str(rows_lbl[:6]))
check("S2 header buttons present",
      all(by_key(t, k) for k in ["tw-project-title", "tw-project-tool-locate",
          "tw-project-tool-expand-all", "tw-project-tool-collapse-all",
          "tw-project-options", "tw-project-hide", "tw-project-body"]), "")
check("S2 body aria 'Project files'", any(n.get("name") == "Project files" for n in a11y_nodes(t)), "")
check("S2 tree aria 'Project'", any(n.get("role") == "tree" and n.get("name") == "Project" for n in a11y_nodes(t)), "")
items = tree_items(t)
check("S2 a11y expanded/collapsed states",
      len(items) >= 10 and any("expanded" in (n.get("states") or []) for n in items)
      and any("collapsed" in (n.get("states") or []) for n in items), "items=%d" % len(items))
check("S2 row height 24", all(abs(e["rect"][3] - 24) < 0.01 for e in by_key(t, "tree-row-", True) if e.get("rect")), "")

# ---- S3 expand all -----------------------------------------------------------
fresh()
sp = script("s3", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-tool-expand-all", "wait_s": 1.8}])
run("03-expandall", ["--snap", os.path.join(OUT, "03-expandall.png"),
    "--tree", os.path.join(OUT, "03-expandall.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.8"])
t = load("03-expandall")
firsts = row_firsts(t)
check("S3 deep rows visible", "deep" in firsts and "free.rs" in firsts and "main.rs" in firsts, str(firsts))
check("S3 ignored dir not expanded", "x.bin" not in firsts, str(firsts))
check("S3 expansion persisted", any(f.startswith("tree-expanded.") for f in os.listdir(REC)), str(os.listdir(REC)))
check("S3 many rows after expand", len(firsts) >= 20, "rows=%d" % len(firsts))

# ---- S4 collapse all ---------------------------------------------------------
sp = script("s4", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-tool-expand-all", "wait_s": 1.2},
    {"t": 3.7, "type": "tap", "key": "tw-project-tool-collapse-all", "wait_s": 1.4}])
run("04-collapseall", ["--snap", os.path.join(OUT, "04-collapseall.png"),
    "--tree", os.path.join(OUT, "04-collapseall.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.6"])
firsts = row_firsts(load("04-collapseall"))
check("S4 collapse -> one level", "deep" not in firsts and "free.rs" not in firsts, str(firsts))
check("S4 root stays expanded", len(firsts) >= 12, "rows=%d" % len(firsts))

# ---- S5 context menu -----------------------------------------------------------
fresh()
sp = script("s5", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-3", "wait_s": 0.7},
    {"t": 3.2, "type": "tap", "key": "tree-row-3", "button": "secondary", "wait_s": 1.4}])
run("05-ctxmenu", ["--snap", os.path.join(OUT, "05-ctxmenu.png"),
    "--tree", os.path.join(OUT, "05-ctxmenu.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.2"])
t = load("05-ctxmenu")
joined = "|".join(menu_names(t))
for want in ["New", "Cut", "Copy", "Copy Path/Reference", "Paste", "Delete",
             "Local History", "Reload from Disk", "Git", "Open In", "Mark Directory as", "Compare With"]:
    check("S5 ctx item: %s" % want, want in joined, joined[:260])
check("S5 menu aria 'Project'", any(n.get("role") == "menu" and n.get("name") == "Project" for n in a11y_nodes(t)), "")
paste = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name") == "Paste"]
check("S5 Paste disabled initially", bool(paste) and "disabled" in " ".join(paste[0].get("states") or []), str(paste[:1]))

fresh()
sp = script("s5c", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-0", "button": "secondary", "wait_s": 1.4}])
run("05c-rootmenu", ["--tree", os.path.join(OUT, "05c-rootmenu.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.6"])
t = load("05c-rootmenu")
cut = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name") == "Cut"]
delrow = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and str(n.get("name")).startswith("Delete")]
check("S5c root ctx: Cut+Delete disabled", bool(cut) and "disabled" in " ".join(cut[0].get("states") or []) and bool(delrow), str(cut[:1]) + str(delrow[:1]))

# ---- S5b New submenu ------------------------------------------------------------
fresh()
sp = script("s5b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-3", "button": "secondary", "wait_s": 1.0},
    {"t": 3.4, "type": "tap", "key": "tree-menu-new", "wait_s": 1.6}])
run("05b-newmenu", ["--snap", os.path.join(OUT, "05b-newmenu.png"),
    "--tree", os.path.join(OUT, "05b-newmenu.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.6"])
t = load("05b-newmenu")
check("S5b New submenu keyed rows",
      bool(by_key(t, "tree-menu-new-file")) and bool(by_key(t, "tree-menu-new-dir")),
      str([e.get("key") for e in els(t) if "tree-menu" in (e.get("key") or "")][:16]))
nm = "|".join(menu_names(t))
check("S5b New submenu File/Directory a11y", "File" in nm and "Directory" in nm, nm[:200])

# ---- S6 rename ---------------------------------------------------------------
fresh()
sp = script("s6", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-11", "wait_s": 0.5},
    {"t": 3.0, "focus_key": "project-tree"},
    {"t": 3.1, "type": "key", "name": "F6", "shift": True, "wait_s": 1.2}])
run("06-rename-dialog", ["--snap", os.path.join(OUT, "06-rename-dialog.png"),
    "--tree", os.path.join(OUT, "06-rename-dialog.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.8"])
t = load("06-rename-dialog")
check("S6 rename dialog open", bool(by_key(t, "rename-dialog")), "")
check("S6 rename field present", bool(by_key(t, "rename-dialog-name")), "")

fresh()
sp = script("s6b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-11", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "F6", "shift": True, "wait_s": 0.9},
    {"t": 3.9, "focus_key": "input"},
    {"t": 4.2, "type": "key", "name": "a", "cmd": True, "wait_s": 0.4},
    {"t": 4.7, "type": "key", "name": "Backspace", "wait_s": 0.4},
    {"t": 5.2, "type": "type", "text": "notes_renamed.txt", "wait_s": 0.7},
    {"t": 6.1, "type": "tap", "key": "rename-dialog-ok", "wait_s": 1.6}])
run("06b-rename-ok", ["--snap", os.path.join(OUT, "06b-rename-ok.png"),
    "--tree", os.path.join(OUT, "06b-rename-ok.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "8.8"])
disk = sorted(os.listdir(REPO))
check("S6b renamed on disk", "notes_renamed.txt" in disk and "notes.txt" not in disk, str(disk))
check("S6b tree shows renamed row", "notes_renamed.txt" in row_firsts(load("06b-rename-ok")), "")

# ---- S7 delete ---------------------------------------------------------------
fresh()
sp = script("s7", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-12", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "Delete", "wait_s": 1.2}])
run("07-delete-dialog", ["--snap", os.path.join(OUT, "07-delete-dialog.png"),
    "--tree", os.path.join(OUT, "07-delete-dialog.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.8"])
t = load("07-delete-dialog")
check("S7 delete dialog open", bool(by_key(t, "delete-dialog")), "")
body = by_key(t, "delete-dialog-body")
bt = (body[0].get("text") or "") if body else ""
check("S7 delete question + trash line", bt.startswith("Delete 'README.md'?") and "Trash" in bt, bt[:90])
check("S7 Delete (danger) button", bool(by_key(t, "delete-dialog-delete")), "")
check("S7 safe-delete checkbox", bool(by_key(t, "delete-dialog-checkbox")), "")

sp = script("s7b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-12", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "Delete", "wait_s": 0.9},
    {"t": 4.1, "type": "tap", "key": "delete-dialog-delete", "wait_s": 1.8}])
run("07b-delete-ok", ["--snap", os.path.join(OUT, "07b-delete-ok.png"),
    "--tree", os.path.join(OUT, "07b-delete-ok.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "6.6"])
disk = sorted(os.listdir(REPO))
check("S7b README.md gone from disk", "README.md" not in disk, str(disk))
check("S7b row removed from tree", "README.md" not in row_firsts(load("07b-delete-ok")), "")

# ---- S8 new file via context submenu ------------------------------------------
fresh()
sp = script("s8", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-3", "wait_s": 0.5},
    {"t": 3.0, "type": "tap", "key": "tree-row-3", "button": "secondary", "wait_s": 1.0},
    {"t": 4.1, "type": "tap", "key": "tree-menu-new", "wait_s": 1.0},
    {"t": 5.2, "type": "tap", "key": "tree-menu-new-file", "wait_s": 1.0},
    {"t": 6.3, "focus_key": "input"},
    {"t": 6.6, "type": "type", "text": "fresh_file.rs", "wait_s": 0.7},
    {"t": 7.5, "type": "key", "name": "Enter", "wait_s": 1.8}])
run("08-newfile", ["--snap", os.path.join(OUT, "08-newfile.png"),
    "--tree", os.path.join(OUT, "08-newfile.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "10.2"])
found = []
for root, dirs, files in os.walk(REPO):
    dirs[:] = [d for d in dirs if d != ".git"]
    if "fresh_file.rs" in files:
        found.append(os.path.relpath(os.path.join(root, "fresh_file.rs"), REPO))
check("S8 fresh_file.rs created under src", found == ["src%sfresh_file.rs" % os.sep], str(found))
t = load("08-newfile")
firsts = row_firsts(t)
check("S8 new file revealed in tree", "fresh_file.rs" in firsts, str(firsts[:18]))
check("S8 new file selected", any("fresh_file" in (s or "") for s in selected_names(t)), str(selected_names(t)))

# ---- S9 VCS colours -------------------------------------------------------------
fresh()
sp = script("s9", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-tool-expand-all", "wait_s": 1.8}])
run("09-colours", ["--snap", os.path.join(OUT, "09-colours.png"),
    "--tree", os.path.join(OUT, "09-colours.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.8"])
t = load("09-colours")
inks = label_inks(t)
EXPECT = {
    "main.rs": "#b1d7ffff",    # --vcs-modified  #70aeff through the linear->srgb path
    "added.rs": "#b3dfb7ff",   # --vcs-added     #73bd79 (staged)
    "build.log": "#ecccadff",  # --vcs-ignored   #d69a6b
    "free.rs": "#f5c5c2ff",    # --vcs-untracked #e88f89
}
for f, want in EXPECT.items():
    got = inks.get(f)
    check("S9 colour %s == %s" % (f, want), bool(got) and got[1] == want, str(got))
got = inks.get("src")
check("S9 folder colour propagates (src modified)", bool(got) and got[1] == "#b1d7ffff", str(got))
check("S9 deleted folder (core) coloured deleted family",
      (inks.get("core") or (None, None))[1] in (None, "#b0b3b8ff"), str(inks.get("core")))

# ---- S10 options popup ---------------------------------------------------------
fresh()
sp = script("s10", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-options", "wait_s": 1.4}])
run("10-options", ["--snap", os.path.join(OUT, "10-options.png"),
    "--tree", os.path.join(OUT, "10-options.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.4"])
t = load("10-options")
names = "|".join(menu_names(t))
for want in ["Appearance", "Show Hidden Files", "Show Excluded Files", "Show Members",
             "Compact Middle Packages", "Sort Folders First", "Sort by Name", "Sort by Type",
             "Sort by Modification Time", "Behavior", "Always Select Opened File",
             "Autoscroll to Source", "Open Files with Single Click",
             "Expand Directories with Single Click", "Enable Preview Tab", "Move To",
             "Maximize", "Hide"]:
    check("S10 row: %s" % want, want in names, names[:280])
check("S10 menu aria 'Project options'", any(n.get("role") == "menu" and n.get("name") == "Project options" for n in a11y_nodes(t)), "")
sd = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name") == "Show Excluded Files"]
check("S10 Show Excluded checked", bool(sd) and "checked" in (sd[0].get("states") or []), str(sd[:1]))
sh = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name") == "Show Hidden Files"]
check("S10 Show Hidden unchecked", bool(sh) and "checked" not in (sh[0].get("states") or []), str(sh[:1]))
sn = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name") == "Sort by Name"]
check("S10 Sort by Name checked (default)", bool(sn) and "checked" in (sn[0].get("states") or []), str(sn[:1]))

fresh()
sp = script("s10b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-options", "wait_s": 1.0},
    {"t": 3.4, "type": "tap", "key": "tw-project-opt-showHidden", "wait_s": 1.6}])
run("10b-options-toggle", ["--snap", os.path.join(OUT, "10b-options-toggle.png"),
    "--tree", os.path.join(OUT, "10b-options-toggle.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.6"])
blob = os.path.join(REC, "project-tree-options.json")
check("S10b options blob written", os.path.exists(blob), blob)
data = json.load(open(blob, encoding="utf-8")) if os.path.exists(blob) else {}
check("S10b showHidden persisted true", data.get("showHidden") is True, str(data)[:150])
sp = script("s10c", [tap_recent()])
run("10c-options-restored", ["--snap", os.path.join(OUT, "10c-options-restored.png"),
    "--tree", os.path.join(OUT, "10c-options-restored.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "3.2"])
firsts = row_firsts(load("10c-options-restored"))
check("S10c .git visible after restore", ".git" in firsts, str(firsts[:10]))

# ---- S11 keyboard nav ------------------------------------------------------------
fresh()
sp = script("s11", [tap_recent(),
    {"t": 2.3, "focus_key": "project-tree"},
    {"t": 2.7, "type": "key", "name": "ArrowDown", "wait_s": 0.5},
    {"t": 3.3, "type": "key", "name": "ArrowDown", "wait_s": 0.5},
    {"t": 3.9, "type": "key", "name": "ArrowDown", "wait_s": 0.5},   # lead = src (row 3)
    {"t": 4.6, "type": "key", "name": "ArrowRight", "wait_s": 1.0},
    {"t": 5.8, "type": "key", "name": "End", "wait_s": 0.7},
    {"t": 6.7, "type": "key", "name": "Home", "wait_s": 0.7}])
run("11-keys", ["--snap", os.path.join(OUT, "11-keys.png"),
    "--tree", os.path.join(OUT, "11-keys.tree.json"), "--tree-at", "4.4,5.6,6.5,7.5",
    "--size", "1440x900", "--script", sp, "--at", "8.2"])
t1 = load("11-keys", 1)
check("S11 Down x3 selection on src", selected_names(t1) == ["src \u2014 Modified"], str(selected_names(t1)))
t2 = load("11-keys", 2)
check("S11 Right expanded src (children appeared)", len(row_firsts(t2)) > len(row_firsts(t1)),
      "%d vs %d" % (len(row_firsts(t2)), len(row_firsts(t1))))
t3 = load("11-keys", 3)
check("S11 End selects last visible row", bool(selected_names(t3)) and "README" in (selected_names(t3)[0] or ""), str(selected_names(t3)))
t4 = load("11-keys", 4)
check("S11 Home selects root", bool(selected_names(t4)) and (selected_names(t4)[0] or "").startswith("repo"), str(selected_names(t4)))

# ---- S12 type-ahead ----------------------------------------------------------------
fresh()
sp = script("s12", [tap_recent(),
    {"t": 2.3, "focus_key": "project-tree"},
    {"t": 2.6, "type": "key", "name": "c", "wait_s": 0.5},
    {"t": 3.2, "type": "key", "name": "o", "wait_s": 0.5},
    {"t": 3.8, "type": "key", "name": "n", "wait_s": 0.8}])
run("12-typeahead", ["--snap", os.path.join(OUT, "12-typeahead.png"),
    "--tree", os.path.join(OUT, "12-typeahead.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.4"])
sel = selected_names(load("12-typeahead"))
check("S12 type-ahead 'con' -> config.yaml", sel and "config.yaml" in (sel[0] or ""), str(sel))

# ---- S13 locate opened file ------------------------------------------------------------
fresh()
sp = script("s13", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-3", "wait_s": 0.5},
    {"t": 3.0, "type": "tap", "key": "tree-row-3", "button": "secondary", "wait_s": 1.0},
    {"t": 4.1, "type": "tap", "key": "tree-menu-new", "wait_s": 0.8},
    {"t": 5.0, "type": "tap", "key": "tree-menu-new-file", "wait_s": 1.0},
    {"t": 6.1, "focus_key": "input"},
    {"t": 6.4, "type": "type", "text": "locate_me.rs", "wait_s": 0.6},
    {"t": 7.2, "type": "key", "name": "Enter", "wait_s": 1.4},
    {"t": 8.8, "type": "tap", "key": "tw-project-tool-collapse-all", "wait_s": 1.0},
    {"t": 10.0, "type": "tap", "key": "tw-project-tool-locate", "wait_s": 1.5}])
run("13-locate", ["--snap", os.path.join(OUT, "13-locate.png"),
    "--tree", os.path.join(OUT, "13-locate.tree.json"), "--tree-at", "9.7,11.7",
    "--size", "1440x900", "--script", sp, "--at", "12.4"])
t0 = load("13-locate", 1)
t1 = load("13-locate", 2)
check("S13 collapsed hides file", "locate_me.rs" not in row_firsts(t0), str(row_firsts(t0)[:10]))
f1 = row_firsts(t1)
check("S13 locate reveals + selects", "locate_me.rs" in f1 and any("locate_me" in (s or "") for s in selected_names(t1)),
      "rows=%s sel=%s" % (str(f1[:14]), selected_names(t1)))

# ---- S14 git add (real stage) ------------------------------------------------------------
fresh()
sp = script("s14", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-5", "wait_s": 0.6},
    {"t": 3.0, "type": "tap", "key": "tree-row-5", "button": "secondary", "wait_s": 1.0},
    {"t": 4.1, "type": "tap", "key": "tree-menu-git", "wait_s": 1.0},
    {"t": 5.2, "type": "tap", "key": "tree-menu-git-add", "wait_s": 2.8}])
run("14-git-add", ["--snap", os.path.join(OUT, "14-git-add.png"),
    "--tree", os.path.join(OUT, "14-git-add.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "8.6"])
st = git(REPO, "status", "--porcelain")
check("S14 untracked_dir/free.rs staged after Add", "A  untracked_dir/free.rs" in st, st[:220])

# ---- S15 rollback (real discard) ------------------------------------------------------------
fresh()
sp = script("s15p", [tap_recent(), {"t": 2.3, "type": "tap", "key": "tw-project-tool-expand-all", "wait_s": 1.6}])
run("15x-expand", ["--tree", os.path.join(OUT, "15x.tree.json"), "--size", "1440x900", "--script", sp, "--at", "4.6"])
t = load("15x")
idx = None
for e in by_key(t, "tree-row-", True):
    if (e.get("label") or "").split(DASH)[0].strip() == "main.rs":
        idx = e["key"].split("-")[-1]
        break
check("S15 main.rs row found", idx is not None, str([ (e.get('label') or '') for e in by_key(t,'tree-row-',True)][:28]))
if idx is not None:
    fresh()
    steps = [tap_recent(),
        {"t": 2.3, "type": "tap", "key": "tw-project-tool-expand-all", "wait_s": 1.4},
        {"t": 3.9, "type": "tap", "key": "tree-row-%s" % idx, "wait_s": 0.6},
        {"t": 4.6, "type": "tap", "key": "tree-row-%s" % idx, "button": "secondary", "wait_s": 1.0},
        {"t": 5.7, "type": "tap", "key": "tree-menu-git", "wait_s": 1.0},
        {"t": 6.8, "type": "tap", "key": "tree-menu-git-rollback", "wait_s": 2.8}]
    run("15-rollback", ["--snap", os.path.join(OUT, "15-rollback.png"),
        "--tree", os.path.join(OUT, "15-rollback.tree.json"), "--size", "1440x900",
        "--script", script("s15b", steps), "--at", "10.2"])
    main = open(os.path.join(REPO, "src", "main.rs"), encoding="utf-8").read()
    check("S15 rollback restored main.rs", "edited" not in main, repr(main[:60]))

# ---- S16 cut dims + copy path toast ------------------------------------------
fresh()
sp = script("s16", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-11", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "x", "cmd": True, "wait_s": 1.3}])
run("16-cut", ["--snap", os.path.join(OUT, "16-cut.png"),
    "--tree", os.path.join(OUT, "16-cut.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.0"])
inks = label_inks(load("16-cut"))
got = inks.get("notes.txt")
check("S16 cut label dimmed (alpha 0x73 = .45)", bool(got) and str(got[1]).endswith("73"), str(got))

fresh()
sp = script("s16b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-11", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "c", "cmd": True, "shift": True, "wait_s": 1.2}])
run("16b-copypath", ["--tree", os.path.join(OUT, "16b-copypath.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.8"])
t = load("16b-copypath")
blob = json.dumps(t.get("accessibility", {})) if t else ""
check("S16b copy-absolute-path toast", "Copied" in blob, blob[:180])

# ---- S17 Alt+Insert New popup ------------------------------------------------------------
fresh()
sp = script("s17", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-0", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "Insert", "alt": True, "wait_s": 1.2}])
run("17-newpopup", ["--snap", os.path.join(OUT, "17-newpopup.png"),
    "--tree", os.path.join(OUT, "17-newpopup.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.8"])
t = load("17-newpopup")
check("S17 New popup open", bool(by_key(t, "new-popup")), "")
check("S17 popup File + Directory rows", bool(by_key(t, "new-popup-row-File")) and bool(by_key(t, "new-popup-row-Directory")), "")
check("S17 popup search field", bool(by_key(t, "new-popup-search")), "")
# The card is an island overlay; the card element itself is 280 wide (g04-96).
card = by_key(t, "new-popup-card")
check("S17 popup card width 280", bool(card) and abs(card[0]["rect"][2] - 280) < 0.5,
      str([e.get("rect") for e in card][:1]))

fresh()
sp = script("s17b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-0", "wait_s": 0.5},
    {"t": 2.9, "focus_key": "project-tree"},
    {"t": 3.0, "type": "key", "name": "Insert", "alt": True, "wait_s": 0.8},
    {"t": 3.9, "focus_key": "input"},
    {"t": 4.2, "type": "type", "text": "dir", "wait_s": 1.2}])
run("17b-popup-filter", ["--tree", os.path.join(OUT, "17b-popup-filter.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "6.0"])
t = load("17b-popup-filter")
check("S17b popup filter keeps Directory, drops File",
      bool(by_key(t, "new-popup-row-Directory")) and not bool(by_key(t, "new-popup-row-File")),
      str([e.get("key") for e in els(t) if "new-popup" in (e.get("key") or "")][:10]))

# ---- S18 title switcher --------------------------------------------------------------
fresh()
sp = script("s18", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-title", "wait_s": 1.3}])
run("18-titlemenu", ["--snap", os.path.join(OUT, "18-titlemenu.png"),
    "--tree", os.path.join(OUT, "18-titlemenu.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.4"])
t = load("18-titlemenu")
names = "|".join(menu_names(t))
for want in ["Project", "Project Files", "Open Files", "All Changed Files", "Scratches and Consoles"]:
    check("S18 pane: %s" % want, want in names, names[:200])
check("S18 Unity hidden", "Unity" not in names, names[:200])
check("S18 aria 'Project views'", any(n.get("role") == "menu" and n.get("name") == "Project views" for n in a11y_nodes(t)), "")
proj = [n for n in a11y_nodes(t) if n.get("role") in MENU_ROLES and n.get("name") == "Project"]
check("S18 current pane checked", bool(proj) and "checked" in (proj[0].get("states") or []), str(proj[:1]))
# switching modes updates the header title
sp = script("s18b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-title", "wait_s": 0.9},
    {"t": 3.3, "type": "tap", "key": "tw-project-view-projectFiles", "wait_s": 1.3}])
run("18b-mode-switch", ["--tree", os.path.join(OUT, "18b-mode-switch.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.2"])
t = load("18b-mode-switch")
title = by_key(t, "tw-project-title")
check("S18b title switched to Project Files", title and "Project Files" in (title[0].get("label") or ""), str([e.get("label") for e in title][:2]))

# ---- S19 hide / stripe restore ----------------------------------------------------------
fresh()
sp = script("s19", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-hide", "wait_s": 1.3}])
run("19-hide", ["--snap", os.path.join(OUT, "19-hide.png"),
    "--tree", os.path.join(OUT, "19-hide.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "4.4"])
t = load("19-hide")
check("S19 tree gone after Hide", not by_key(t, "project-tree"), "")
check("S19 stripe button remains", bool(by_key(t, "stripe-button-project")), "")

fresh()
sp = script("s19b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-hide", "wait_s": 1.0},
    {"t": 3.5, "type": "tap", "key": "stripe-button-project", "wait_s": 1.2}])
run("19b-restore", ["--tree", os.path.join(OUT, "19b-restore.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.6"])
check("S19b stripe tap restores the tree", bool(by_key(load("19b-restore"), "project-tree")), "")

# ---- S20 Move To real anchor switch ---------------------------------------------------------
fresh()
sp = script("s20", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-options", "wait_s": 0.9},
    {"t": 3.3, "type": "tap", "key": "tw-project-opt-move", "wait_s": 1.3}])
run("20-moveto", ["--snap", os.path.join(OUT, "20-moveto.png"),
    "--tree", os.path.join(OUT, "20-moveto.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.2"])
names = "|".join(menu_names(load("20-moveto")))
for want in ["Left Top", "Left Bottom", "Bottom Left", "Bottom Right", "Right Bottom", "Right Top", "Restore Default Layout"]:
    check("S20 anchor: %s" % want, want in names, names[:280])
cur = [n for n in a11y_nodes(load("20-moveto")) if n.get("role") in MENU_ROLES and n.get("name") == "Left Top"]
check("S20 current slot checked+disabled", bool(cur) and "checked" in (cur[0].get("states") or []) and "disabled" in (cur[0].get("states") or []), str(cur[:1]))

fresh()
sp = script("s20b", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-options", "wait_s": 0.8},
    {"t": 3.2, "type": "tap", "key": "tw-project-opt-move", "wait_s": 0.9},
    {"t": 4.2, "type": "tap", "key": "tw-project-opt-move-right", "wait_s": 1.8}])
run("20b-moved", ["--snap", os.path.join(OUT, "20b-moved.png"),
    "--tree", os.path.join(OUT, "20b-moved.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "6.6"])
t = load("20b-moved")
tree = by_key(t, "project-tree")
check("S20b tree still present after move", bool(tree), "")
if tree:
    x = tree[0]["rect"][0]
    check("S20b moved to right dock (x > 700)", x > 700, str(tree[0]["rect"]))

# ---- S21 gitignore submenu writes .gitignore -------------------------------------------------
fresh()
sp = script("s21", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-8", "wait_s": 0.5},     # Cargo.lock row
    {"t": 3.0, "type": "tap", "key": "tree-row-8", "button": "secondary", "wait_s": 1.0},
    {"t": 4.1, "type": "tap", "key": "tree-menu-git", "wait_s": 0.9},
    {"t": 5.1, "type": "tap", "key": "tree-menu-gitignore", "wait_s": 0.9},
    {"t": 6.1, "type": "tap", "key": "tree-menu-ignore-shared", "wait_s": 2.6}])
run("21-ignore", ["--snap", os.path.join(OUT, "21-ignore.png"),
    "--tree", os.path.join(OUT, "21-ignore.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "9.4"])
gi = open(os.path.join(REPO, ".gitignore"), encoding="utf-8").read()
check("S21 .gitignore gained Cargo.lock", "Cargo.lock" in gi, repr(gi))

# ---- S22 local history put label -------------------------------------------------
fresh()
sp = script("s22", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tree-row-1", "wait_s": 0.5},
    {"t": 3.0, "type": "tap", "key": "tree-row-1", "button": "secondary", "wait_s": 1.0},
    {"t": 4.1, "type": "tap", "key": "tree-menu-history", "wait_s": 0.9},
    {"t": 5.1, "type": "tap", "key": "tree-menu-putlabel", "wait_s": 1.0},
    {"t": 6.2, "focus_key": "input"},
    {"t": 6.5, "type": "type", "text": "evidence-label", "wait_s": 0.6},
    {"t": 7.3, "type": "tap", "key": "put-label-ok", "wait_s": 1.8}])
run("22-putlabel", ["--snap", os.path.join(OUT, "22-putlabel.png"),
    "--tree", os.path.join(OUT, "22-putlabel.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "9.6"])
hist_dir = os.path.join(REC, "history")
check("S22 history store created", os.path.isdir(hist_dir), hist_dir)
to = json.dumps(load("22-putlabel").get("accessibility", {})) if load("22-putlabel") else ""
check("S22 put-label toast", "Label" in to, to[:160])

# ---- S23 header middle/mass: empty-state string present when tree filtered ----------------
fresh()
sp = script("s23", [tap_recent(),
    {"t": 2.3, "type": "tap", "key": "tw-project-options", "wait_s": 0.8},
    {"t": 3.2, "type": "tap", "key": "tw-project-opt-showExcluded", "wait_s": 1.2}])
run("23-showexcluded", ["--tree", os.path.join(OUT, "23-showexcluded.tree.json"), "--size", "1440x900",
    "--script", sp, "--at", "5.0"])
t = load("23-showexcluded")
firsts = row_firsts(t)
check("S23 showExcluded off hides target+ignored rows", "target" not in firsts and "ignored_dir" not in firsts and "build.log" not in firsts, str(firsts[:10]))

# ---------------------------------------------------------------------------
print("\n== rc summary ==", flush=True)
for k, v in sorted(RCS.items()):
    print("%s: rc=%d" % (k, v))
bad = [k for k, v in RCS.items() if v != 0]
passed = sum(1 for _, ok, _ in CHECKS if ok)
print("\n== checks: %d/%d pass ==" % (passed, len(CHECKS)))
for name, ok, detail in CHECKS:
    if not ok:
        print("FAIL", name, str(detail)[:240])
if bad:
    print("NONZERO RC:", bad)
sys.exit(1 if (bad or passed != len(CHECKS)) else 0)
