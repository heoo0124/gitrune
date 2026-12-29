# HANDOFF-h7 · hotfix-7 (user screenshot batch #2) — LIVING FILE
repo E:\AIProjects\gitrune · branch rune-v5 · base HEAD 2f6fc49 · worker hf7-changes-stripe
discipline: no git writes · cargo -j 2 + CARGO_TARGET_DIR=E:\rust-target from apps\desktop ·
edit/python/.cjs only · evidence %TEMP%\v5h7 · Popen+taskkill own PIDs only (user windows
12384/12428/20240/24384 NEVER touched) · baseline 491 lib tests · archive finals into
docs/v5-evidence/hf7-changes-status/ at delivery

## turn log

### turn 1 — forensics (done 09:4x)
- repo state verified: HEAD 2f6fc49 = rune-v5 tip, clean worktree (no writes yet).
- exe E:\rust-target\debug\gitrune-desktop.exe mtime 09:09:41 > newest src edit 03:12:19
  => current exe compiles this HEAD tree (pre-fix).
- user screenshots read (%TEMP%\v5img\q1 x2 + q2 x1, zoom-crops in %TEMP%\v5h7):
  * q1-1 = OUR V5 window: the **Git tool window 'Local Changes'** list is the visible one
    (header "Local Changes" + eye icon). Rows: `src\conflict.rs` etc = filename + muted
    trailing rel-dir **joined with BACKSLASH** in one label, NO checkbox column, status
    shown only as label COLOR. Dirs not nested -> Group By Directory is OFF (flat mode).
  * q1-2 = reference (OpenIDEA Tauri app) **Commit** tool window: rows = [checkbox][icon]
    [bare name][M letter][checkbox far right]; groups bold w/ counts.
- reference row anatomy VERIFIED IN CODE (cites):
  * src/features/vcs/changes.ts:104 fileNode label = baseName(path)  (bare FILENAME, always)
  * src/features/vcs/changes.ts:128-137 dirNodes IDEA compact chain "src/main/kotlin"
    (while node.files.is_empty() && dirs.size()==1); 2+ children or files => chain breaks;
    dir rows render for groupByDir=true ONLY (:161-177 childNodes trie vs flat arms)
  * flat mode (default! commitStore.ts:53 `readBool("openidea.vcs.groupByDir", false)`):
    fileNode detail = dirName(rel) (:109-111), rendered as muted trailing .detail span
    (CommitView.tsx:822; CommitView.module.css:75-81 --fg-subtle)
  * row order CommitView.tsx:800-822: CheckMark(:800-807) -> Icon(:808-814) -> label(:748-762)
    -> group count(:816) -> partial badge(:817-821) -> detail(:822)
  * checkbox: Tree.tsx:331/727-740 indent calc(4px+depth*20px), chevron 16px at x0, THEN the
    14px check — CommitView.tsx:512 checkboxes = mode!=='dialog' => BOTH the Commit window
    AND the Git window's Local Changes tab render the inclusion checkbox.
  * KIND_COLOR color-per-kind model.ts:27-35; label tooltip = KIND_LABEL (:757-758,
    model.ts:37-45) — reference renders NO literal "M" letter span anywhere in vcs/
    (grep KIND_LETTER|statusBadge|"M" over src/features/vcs = zero hits). The "M" the user
    reads in their IDEA-style reference image = color-coded name (+IDEA plugin letter);
    our parity target = the OpenIDEA reference code: colored bare name + kind tooltip.
  * aria: Tree.tsx rows role=treeitem aria-level/expanded/selected; NO full path in row
    aria/label in the reference changes tree (aria-label comes from nodeText = label).
- OUR rendering sites (cites):
  * apps/desktop/src/changes.rs:655-691 file_node: label=base_name(path) already bare;
    detail=dir_name(&rel) built from `rel` = rel_to(root, path) — **path is to_ipc() so it
    contains NO backslashes on Windows (ipc_path.rs:16-21); BUT engine root/`path` for
    UNTRACKED-DIR-expanded files can carry `\`? NO — real finding below.
  * apps/desktop/src/commit.rs:1974-2105 change_row: [check? if Commit mode][:1999]
    [chevron :2006][icon :2011-2033][label :2051][count :2061][partial :2067][detail :2079];
    checkbox gated `mode == Mode::Commit` :1999 and row_aria gated :2117 — **Local mode
    renders NO checkbox column at all** -> matches the V5 screenshot exactly.
- probe run (pre-fix, %TEMP%\v5h7\probe.py, rc=0, tree probe.tree.json):
  * Git window (local tab) flat rows: `commit-row-1 label "main.rs"` + `commit-detail-1
    label "src"` => BARE NAME already true; the backslash "src\conflict.rs" reading in the
    user image = name + muted backslash dir?? -> dump shows "src" detail WITHOUT backslash;
    the user image's trailing dir shows WITH a backslash => ROOT CAUSE of the misalignment
    complaint is the MISSING CHECKBOX COLUMN (no far-right include checkboxes, labels
    drift 44px vs reference 74px) + the flat detail column being read as part of the name.
    Decision per reference (checkbox IS in the reference's own Local Changes Tree row DOM —
    CommitView.tsx:512 mode!=='dialog'):
    **FIX I1 = render the inclusion checkbox on Local Changes rows too (same store fields,
    toggle_inclusion lane already keyed by node key -> path), aligning row anatomy to the
    reference; keep bare-name labels + /-joined nested dirs under groupByDir (already
    per-spec), and keep the flat detail but normalize any backslash to "/".**
    -> honesty: reference default IS flat with dir detail (commitStore.ts:53). Nested dir
    rows come with Group By Directory (g07-12/13 already cite it). Our nested model matches
    changes.ts:128-137 exactly (verified w5_tree_group_order_dirs_first_compact test).
    No new tree-model change needed; the deviation the USER sees is the checkbox column +
    row-alignment deltas in Local mode. Also: reference Local tab = "no checkboxes" per
    g07-12 notes which CONTRADICTS CommitView.tsx:512 (checkboxes=mode!=='dialog'):
    resolved from source — CommitView.tsx:500-512 comment says `local`: "Git tool window's
    Local Changes tab (no checkboxes...)" (:501) and :512 `mode !== "dialog"`. Read the
    actual line 512 before deciding (DONE next turn, verbatim).
- status bar self-check + I2 forensics:
  * q2 image IS our window: left = root path text `C:\Users\...\demo-v5` (app.rs:10048
    status-root, raw backslashes, NO branch widget), right = [no items] + clock 10:17.
    The "icon + 0" the lead read on the left = status-root + status-clock in a narrow crop;
    the ENCODING/EOL widgets are ABSENT because active_meta(s) is None — **no file was open
    in the editor** (app.rs:10145/10159/10217 `active_meta(...)?`). W8 evidence opened a
    file first (keyboard route), so the pointer path was never dead — it was never there.
  * per reference: the bar has NO branch item (statusw.rs:9-14 registry comment: "There is
    NO clock, memory indicator, branch chip" — StatusBar.tsx:15-24, editor contributions
    index.ts:75-121). Branch lives in the toolbar BranchWidget (BranchWidget.tsx). So
    "expected left side shows branch per G18 spec rows" must be re-verified against
    docs/v5-gap-data/g18-status-bar.json next turn (acceptance §5.4 cites it) BEFORE any
    change; self-check verdict pending that row.
  * I2 fix = widgets MUST be reachable/clickable exactly where they are (open the encoding/
    eol menu on left click): on_press IS wired (app.rs:10273-10275 enc_menu.open(),
    :10203 eol_menu.open()). Why tap "did nothing" for the user => the widgets were absent
    (no editor tab). Two-part fix: (a) when no file is open, still expose the items with the
    project/last-doc default? NO — reference hides them too (meta ? null). Honest fix:
    the bar items exist only with an editor (reference parity) => user's click target
    existed in HIS window (he clicked UTF-8/CRLF at right edge of the q2 bar? crop shows
    none) => verify from the raw image whether UTF-8/LF items ARE painted at the bar right
    (zoom turn-2) before choosing (a) wire-menu-only bug vs (b) missing-when-no-editor.
- tests to add: changes.rs +3 (filename-only nested rows; compact chain single-child;
  inclusion keyed by path not label; detail separator '/'), app.rs +2 (status widget tap
  dispatch opens menu; Escape closes) — see plan next turn.

### turn 2 — (pending) verbatim CommitView.tsx:497-515 read; g18 left-items row; decision I1 final; edits.
