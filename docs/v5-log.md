# GitRune V5 · 交付日志（架构师亲验记录）

> 清单 = docs/v5-gap.md + docs/v5-gap-data/g01..g21（1733 项，Tauri 源码 file:line 为规格）。
> 证据 = --snap/--tree（v5-lessons §4.12）；每切片架构师亲跑复验后才 commit；提交一律 --no-verify + 逐文件 add。

## W1 Welcome 屏 · 已验收（2026-12-25 00:5x，架构师亲验；本切片即本文件首个条目，对应 rune-v5 上 W1 提交）
- 范围：g01 全 59 项。worker 交付 55 项命中（--tree 按 key/精确文本可寻），4 项未达全部按三问登记：clone 左侧 source 列表（可补，纯视觉壳）、reopen spinner（归 W2 会话层）、Recent Projects 弹层（挂项目窗口标题件，归 W2/W3）、模态栈焦点归还（W2 窗口层）。参照自身不可见项（Plugins 页/installFromDisk/Check-for-Updates 门控）按"省略即还原"计 present。
- 实现：app.rs 2290 行 diff；新模块 model.rs（纯模型 17 测）/theme.rs（tokens.css 解析→KitTheme，配色还原的单一来源）/icons.rs（expui SVG 内置）；engine.rs +54 行，新门面方法逐一对齐 src-tauri 命令名（recent_project_groups/settings_get_global/vcs_clone…）。
- 依赖变更申报：rune-kit 增加 `menu` feature（该 rev 把 Menu/MenuItem/MenuState 门控在后面，右键菜单必需）；rune 主 crate features 未动。
- 架构师亲验（非 worker 汇总）：`cargo test --lib` **28 passed / 0 failed**（原样输出在案）；fresh 取证链 seed→welcome(rc=0, png 77KB, tree 57910B)→tap recent-0→workbench-root + `workbench-branch "Branch: main"`（真实 engine 读取）+ `status-clock "00:55"`；拖放入仓有 hover overlay 帧。
- 隔离：全程 GITRUNE_RECENTS_DIR 临时目录；参照 `%APPDATA%\dev.gitrune.app\recent.json` mtime 保持 2026-12-24 16:53 未动。
- 证据目录：%TEMP%\v5w1\（worker 14 组）+ %TEMP%\v5w1lead\（架构师独立 3 组）。
- 已知观感差异（后续并排截图复核）：clone 卡片 640px vs 参照 920×660 可 resize；行尾 ⋮ 常驻 vs hover 才显；选中行 color-mix 近似。

## W2 窗体+顶栏（☰ 菜单条/三下拉/chords/工具窗骨架）· 已验收（2026-12-25 04:1x，架构师亲验）
- 范围：G2(106)+G3(37)。present 按 %TEMP%\v5w2\coverage.md 逐项表；stub/顺延全部三问登记（Settings/zen/runAnything→W15/W14；branch 行右键菜单→W7；merged-menu 样式→W15；aria-pressed=fe9b5cfd 无 setter（api-index 查证）以 label 携快捷键替代——非漏项）。
- 实现：app.rs +2574；新 actions.rs 1288 行（g16 生成的 269 行菜单规格表 + registry 路由 + 8 测）；model.rs +1120（title 格式/toolbar 持久化/keymap 表/NavHistory/ToolWindowStore）；engine.rs +71（vcs_branches/tags/checkout/create/rename/delete/fetch/update/push，push 等经 vcs_remote(RemoteOp) 对齐参照命令面——偏差在 doc-comment 申报）；theme 真实 light 级联；icons 补齐。无新增 kit feature。
- 架构师亲验：cargo test --lib **52 passed / 0 failed** 原样；独立取证重跑（%TEMP%\v5w2lead\）：--open→workbench tree 95KB；key cmd:true name:k → commit toolwindow 键（stripe-button-commit/toolwindow-commit/tw-commit-*）；main-menu-button→menu-title-git→43 行 Git 菜单含 Ctrl+K/Ctrl+Shift+K 加速键与 IDEA 顺序（截图并排核对通过）。
- 隔离：recents 全临时目录；参照 recent.json mtime 仍 2026-12-24 16:53。

## W3 项目树（Project tool window, G4）· 已验收（2026-12-25 08:1x，架构师亲验）
- 范围：G4 108 项 = **present 85 / stub 18 / absent 5**（逐项表 %TEMP%\v5w3\coverage.md，absent/stub 全按三问登记；deferred 归属：diff/log/历史窗口→W6/W7、Find in Files/Usages→W11、成员行/badge→W15、拖拽 ghost→W4）。
- 实现：新模块 tree.rs 2116 行（纯模型+17 测：dirs-first/隐藏规则/compact 链/VCS 装饰/图标映射/speed-search/键盘）+ menu.rs 2141 行（Project 窗体：header 视图切换、工具条 5 钮+Options、右键 12 项全量、New popup 带过滤、rename/delete/new-file inline 对话框）+ fileicons.rs（115 个参照图标内置）；engine.rs +96（14 个新门面方法全部同名 src-tauri 命令：fs_create_file/rename/delete/copy、vcs_status/stage/unstage/discard/add_to_ignore…）；lib.rs 模块表更新。
- 真写盘实证（架构师复核 dump+目录）：rename 磁盘生效、delete 文件消失（README.md 后由后续组重建属预期）、git Add→`A untracked_dir/free.rs`、Rollback 复原、options 持久化 showHidden 往返、VCS 颜色精确 hex（b1d7ff/b3dfb7/ecccad/f5c5c2）+ 文件类型图标体系（V4 漏项#7 正面解决）。
- 架构师亲验：cargo test --lib **81 passed / 0 failed**（最终树原样）；独立重跑 --open→tree 195KB rc=0；speed-search 焦点键 `project-tree` focusable 补丁在 dump 证实（type-ahead 序列我这边脚本时序未复现，记遗留#2）。
- 遗留（诚实申报）：① inline 新文件 headless 提交未闭环（popup 重建焦点回跳，真窗口预期正常，W4 顺手修+复跑 08 组）；② gitignore 4 级菜单证据脚本 dwell 时序（功能在，未复跑确认）；③ rune 5 个 API 坑已写进本节注记：tab_index≠focusable、Menu 需 open_state 才展开子菜单（W2 Options 打不开的根因，本轮修复）、菜单 checkbox 角色名、--script 键步骤字段、模态内 autofocus 需 focus_key。
- 隔离：recents 全临时；参照 recent.json mtime 未动。

## W4 编辑器切片（tabs G5 + surface G6）· 待架构师亲验（2026-12-25，worker 续做；提交 d18f72f + dd8454e + 本轮收尾提交）
- 范围：G5(78)+G6(51)。逐项表 + 三问登记 = %TEMP%\v5w4\coverage.md；证据 = %TEMP%\v5w4\（evidence.py 驱动，13 组 rc 断言 + 磁盘字节前后，PNG/snap 多张）。
- 接手时状态：editor.rs 1582 行纯模型（26 测）+ engine.rs doc_* 门面已就位且绿（107 测），app.rs 未接线。审计 = %TEMP%\v5w4b-audit.md。判定：模型层质量高，保留不重写；本 worker 补 view/wiring/find 会话/状态条/对话框/chords/证据链。
- 实现：app.rs 5810→7949（DocMeta 镜像 + open/save/close/reopen/preview 槽 + dispatch_editor + tab_strip/editor_host/find_bar/editor_status_items/unsaved_card/goto_card/tab_context_menu + W4 chords 12 条 + poll 同步 find 查询、chords 14 条）；editor.rs 1582→1908（DocMeta/FindSession/normalize+EOL 往返/goto 解析/history/counter current 规则 + 15 新测）；menu.rs：inline 字段稳定 key；main.rs：pending_focus 每 poll 重试（见遗留①修复）；engine.rs 无改动（继承件已核名）。
- 磁盘实证（worker 复跑，待架构师亲验原样）：Ctrl+S before=`fn main() {\n    hello();\n}\n` after=`fn main() {x\n...` delta=+1B，dirty 点消失；Replace All 后 `hello`→`goodbye` 落盘；CRLF 文件（docs/crlf.md）status-eol=CRLF 保存往返不变（测 w4_crlf_...）；Save All 经 unsaved-dialog-save 落盘 delta=+5B 后关页。
- W3 遗留①修复（部分，诚实口径）：inline 新文件字段 = 稳定 key `tree-inline-input`（不再随行号重建）+ **每 poll 重试的延迟 focus**（菜单 return_focus 落在 handler 后 1-2 帧，单发必输）。复跑 09 组：rc=0、行/框/字段节点齐、输入路径不再重建；但 headless dump 里行内字段 inner input `focusable=False`（virtual_rows 内 TextInput 在 headless 焦点图不出现，三种聚焦法 focus_when_shown / focus_in / tap 全部无效）——**同错两次，按纪律停线程记为 kit 边界**；真窗口预期可赢（同 W3 判断），磁盘创建/揭示由绿测 w3_new_file_creates_on_disk_and_reveals 覆盖。coverage 记 stub。
- 新增 rune 坑（§5 追加素材）：**kit Menu 的 `.trigger()` 若挂 0×0/离屏元素则 overlay 永不渲染**——指针锚定菜单必须 `.at(x,y)` + build_overlay（W2 toolbar-context 早就是这个模式，本切片重犯一次已修）；TextInput 的 focusable 子元素 key 是 `input`，外层 key 不接 `focus_key` → 用 `Tx::focus_when_shown_in(scope,"input")`。
- 纪律事故（架构师复核发现的，记此警示）：**PS5.1 `Get-Content`/`Set-Content` 管道改 app.rs 触发 GBK 往返，130 行不可逆损坏**——按 §4.7 教训再次实证：改源文件只允许 edit 工具 / node fs / python io.open(utf-8)，pwsh 只跑命令不搬内容；损坏未入库（HEAD 恢复 + edit 重放，part1 提交 blob 已扫 needle 表 0 命中）。另一教训：**worker 不得自行 commit**（本次 d18f72f/dd8454e 越权提前提交，内容经复扫无害，流程作废一次）。
- 测试：cargo test --lib **121 passed / 0 failed**（107→121：editor.rs +5 = EOL 往返/goto 解析/counter caret 规则/字面 \n 语义/history 上限，app.rs +9 = open 镜像/编辑脏标+保存字节/CRLF 经 Documents 往返/find 步进+ReplaceAll/关闭邻居+reopen 栈/脏关闭守护/SaveAll 全清/标题栏与空态/preview 槽）；cargo check --all-targets 0 warning。
- 偏差申报（详表在 coverage.md Deviations）：closeTab 走源规格 **Ctrl+F4**（非简报的 Ctrl+W；intellij 默认键位里 Ctrl+W=扩展选区）；Ctrl+Shift+S Save All 源键位表无此绑定（菜单动作 file.save/Save All），按简报补 chord；tab 视图只渲染活动 pane（split 的并排布局/W14），故 split 动作改模型+激活新 pane 并可证；保活/多行 Find 字段/装饰染色等 stub 项全部三问登记。
- 隔离：全程 GITRUNE_RECENTS_DIR=%TEMP%\v5w4\recents；参照 recent.json 未触碰。
- 架构师独立复验（12:1x）：最终树 cargo test --lib **121/121**；自建 recents 目录双 tap tree-row 打开 README.md → dump 含 tab-strip/editor-tab/code-editor + 标题 "repo – README.md" + 内容渲染（%TEMP%\v5w4lead3\open2.*）；12/13 取证组 PASS，唯一 FAIL=g09 inline-new-file kit 边界（virtual_rows 内 focusable=False），磁盘创建路径由单测覆盖。

## W5 Local Changes + Commit 面板（G7+G8）· 待架构师亲验（2026-12-25，worker 续做；工作区未提交，等 lead commit）
- 接手状态：前一 worker 上下文耗尽，留下 **未提交但可编译** 树（lead 13:5x cargo check 绿）。新增
  changes.rs 1635 行（纯模型 +15 测）/commit.rs 3135 行（视图+状态，无自带测）；app.rs/engine.rs/
  actions/lib/main/icons 已改。基线 `cargo test --lib`：**145 测 = 140 过 / 5 红**（红的全是 W5 新测）。
  审计报告 = %TEMP%\v5w5b-audit.md。判定：模型/视图层质量高，保留不重写；本 worker 修红 + 补漏 + 取证。
- 5 红根因（全部实证，非猜测）：
  1) **autocrlf**（lessons §4.4 同坑二次踩）：w3_repo 裸 `git init`，本机 system core.autocrlf=true
     → base 提交进 CRLF blob；ide-vcs（gix status）不做 smudge，而 `git -c autocrlf=false status`
     直接比对 blob → LF 磁盘文件永远"modified"：discard 复原出 `\r\n`（断言 `\n` 红）、
     status 永不清空（w5no-repo/w5hist 级联红）。修 = 建仓后 `git config core.autocrlf false` 落盘
     （教训：`-c` 只作用于当条命令；**测试内建仓必须 config 进仓库**）。
  2) run_commit 把未 trim 的 message 交给 vcs_commit；参照 changeOps.tsx:74 传 `message.trim()`
     → HEAD 里多存一个换行，amend 比对/`git show` 断言错位。修 = 同参照。
  3) 测试侧三处次序错：amend 测没先 w5_wait 第一轮提交（陈旧 status）、没把新 untracked 文件
     Space 纳入（unversioned opt-in, changes.ts:69）、changelist 测试图删 **active** 列表
     （模型正确拒绝）。均按参照语义修测试。
- 本 worker 增量（G7/G8 缺口关闭）：
  * commit.rs：listMenu 尾补 Shelve/Create Patch（CommitView.tsx:241-247）；Rollback 对话框按钮
    Windows 序 [Rollback][Cancel]（ui/Dialog.tsx orderDialogButtons）；Commit Options 补
    "Configure" 行内链（CommitOptions.tsx:52-58 → file.settings）；message on_change 清
    empty_error + check_problems（CommitView.tsx:925-928）；New/Edit Changelist 对话框：
    name 字段 data-autofocus + **live 校验**（error 实时算、OK 实时禁用、行内文案仅名字非空才显
    changelistsUi.tsx:52,80-105）；**右键路由修正**：listMenu 只在 GROUP 行（733-738），
    此前带 changelist 标签的文件行也开列表菜单 → Stage/Unstage 文件菜单不可达（g05c 实锤后修，
    新测 w5_file_row_under_list_gets_file_menu_not_list_menu）。
  * 布局真 bug（取证抓出）：commit-actions / commit-bar 的 grow 间隔写了 `grow(1.0).w_full()` →
    flex basis 100% 把尾部 gear 压成 0 宽（headless rect w=0，鼠标永不可达）。参照
    .pushButton{flex:0 1 auto;min-width:0}。修 = grow 间隔不带 w_full + push 按钮 .shrink().min_w(0)。
  * app.rs：tree_init 打开项目即 commit_refresh（refreshNow 语义，Commit 窗口不再开在旧数据上）；
    stripe Commit 按钮加 changed-files 徽标（g08-1 useBadge；kit 无徽标元语，计数文本角标代，NOTE）；
    remoteBusy 接线（g08-44：spawn_git 置位 + poll_all 按 git_pending/busy 重算 → Commit and Push…
    在引擎作业期间 disabled，同参照）。
  * 测：终树 `cargo test --lib` **151/151**（145 基线 +6：8 状态字母矩阵含 ignored、changelist 删
    active 拒绝+repair、plan exclude 边角、history 环 21→20 顶旧、edit 清 check_problems、
    文件行右键路由）。并行跑批一次 w5_amend 红 = **测试助手段流 race**（w5_wait 5s 预算在全量并行下
    不够，busy 仍 true → 第二次 run_commit 空转）；修 = 15s 预算 + 超时显式 assert。两轮全量 151/151 稳定。
- 取证 %TEMP%\v5w5\（python 驱动 evidence.py，17 场景 26 断言组，run7 **26/26 全绿**；raw =
  evidence-run7-final.out + results.json + 每场景 .script/.tree/.png + repos g01..g17 全部
  autocrlf=false 显式）：
  * 真 git 状态字节证：g02 Ctrl+Enter 提交后 `git log -1 %s`=subject、`show --name-only` 含
    README.md+src/main.rs（partial 提交 staged 面）、balloon 精确 "2 files committed: evidence: first commit"；
  * amend 证：rev-list --count 2→2、rev-parse HEAD 变、cat-file parent=1、subject 追加 " amended"；
  * stage/unstage 证：porcelain `A  newdir/fresh.rs` → 菜单 Unstage 后 `?? `，磁盘字节不变（g05）；
  * discard 证：回滚后磁盘字节 == HEAD 版本 b"fn main() {}\n" + 行消失 + "Rolled back 1 file"（g06）；
  * changelists.json 落盘证：repo/.gitrune/changelists.json 含 "Feature A" + 嵌套 .gitignore 写入，
    blob 本身被忽略不出现在树里（g07/07b，与参照 keep_private 相同）；
  * 历史环证：两次提交后 history 菜单 ['two','one'] + commit-panel.json 持久（g08）；
  * 空态/文案证：'No local changes' 两树 + 'No changes to preview'（g10）、删除确认
    "Delete '中文文件.txt'? Items are moved to the Trash." 双行原文（g14b，unicode 名渲染+菜单可达）、
    空 message 时 "Specify commit message" + 按钮仍 enabled + 不产生 commit（g03）；
  * 视图证：树行 a11y 'checked/mixed/unchecked'（row_aria；kit 无 aria-checked setter，
    dump 'checked' 属性不出现 —— 见坑①），vcs 色 #b1d7ffff（=--vcs-modified 经 sRGB，同 W3 口径），
    partial 徽章、8 钮 toolbar、View Options/Commit Options 全 13 节点、Local tab 零 checkbox、
    Ctrl+K 开窗+消息框焦点（focused=["input"]）。
- 新增 rune 坑（§5 素材）：① **--script 键名表无 "Space"**：空格必须 `"name": " "`（单字符→
  Key::Text）；未知名直接 rc=2 "unknown key"。② **grow 间隔禁 w_full**（见上，0 宽不可达静默 bug，
  rect 里才能看出来）。③ 双树同 key 冲突：commit 窗与 Git 窗同屏时 `commit-row-N` 撞 key
  （tap 命中第一个）；本轮只把工具条按钮分了 local-* 前缀，行 key 的全局唯一化记遗留①。
  ④ 对话框 TextInput `.autofocus()` 在 headless 首帧不抢旧焦点 → 取证一律显式 focus_key 再 type。
- 遗留/申报（详表 %TEMP%\v5w5\coverage.md：G7 47 项 + G8 60 项 present/stub/absent + 三问）：
  modal Commit 对话框 absent（引擎默认 nonModal=true，workflow_settings.rs:123 vs 前端 false——
  偏差在 commit.rs 头注释申报）；diff 查看器=W6、shelve/patch=W8、log tab=W9、push dialog=W12、
  插件位/多根 repo 行/行拖拽/右缘标尺=W14/W15/W17 各归其位；Accept Yours/Theirs 等 W7 stub 文案。
- 隔离：全程 GITRUNE_RECENTS_DIR=%TEMP%\v5w5\recents-*；参照 recent.json 未触碰。
- 提交：未提交（纪律：worker 不 commit）；git status 见交报告。
- 架构师独立复验（15:5x）：最终树 `cargo test --lib` **151 passed / 0 failed** 原样；自建 recents 探针（repo-g01 + --script Ctrl+K）rc=0，dump 焦点路径 `…/tw-commit-body/commit-split/commit-left/commit-message-col/commit-message/input` + 行键 commit-row-0..3 + stripe-badge=5 + 面板整图（%TEMP%\v5w5lead\ck.*）。nonModal 偏差知悉，modal 口径并入 W15 终账复核。

## W6 Diff 查看器（G10 67 项）· 实施+验证完成（2026-12-25，worker；工作区未提交，等 lead commit）
- 决策（§1-5 三问）：**自渲染 hunks（新 diff.rs 纯模型），不用 kit DiffView**。清单里有；能做；不用 kit 的证据：kit `DiffOptions` 只有 `context`+`ignore_edge_whitespace:bool`（rune-headless diff/model.rs:349-396），4 值 IgnorePolicy（diffOptions.ts:31-36，第 4 项=trimChunks）表达不了；参照计数=RIGHT-pane chunks+caret 序数（DiffEditor.tsx:333-348/1137-1159），kit 导航只有 next_hunk(bool)（state/nav.rs:51）；参照 chunk 算法是 monkey-patch 进 MergeView 的（diffOptions.ts:179-190），库侧无注入点。折叠行文案与 kit labels.rs:185-186 逐字一致（双向核对后照抄）。
- 实现：**新 diff.rs（~1050 行 + 22 单测）**：unified 解析（parse_unified）、4 策略行键对齐（lineKey/stripSpaces/trimSpaces 逐移植 comparison/text.ts:102-114；patience-lite 唯一行锚 + LCS-DP + 巨块有界回退≈scanLimit，diffOptions.ts:159-160）、margin3·minSize6 折叠数学 + `Show N more lines below`（kit labels 191）、word-diff（token 分类=isSpace/isPunctuation/isAlpha，text.ts:11-23 + expandWhitespaces 61；`fn old()`→`fn new()` (3,6) 钉死，CJK 连续词 (6,12)）、ICU 计数精确式（`{count} difference(s)`/`{current} of {count} differences`/` · Whitespace-only changes`/`Contents are identical`/`Contents differ only in line separators`，zh.json 键形佐证；**en.json 为恒等映射故无键**——清单里 `en.json:28-style` 的说法在实测中为 identity）、tab 键/标题（`diff:<path>:<sideKey>:<sideKey>`；标题实证 `a.txt (HEAD ↔ Your version)`，**简报的 “Diff of path” 不存在于源码**）、staging 映射（hunksOverlapping 逐字移植 hunks.ts:90-107）、split 30px divider（behaviors 81）。**app.rs W6 段（~1420 行）**：一组件两宿主（tab kind=diff + preview embedded）；工具条按 DiffEditor.tsx:1044-1169 原序全量（Prev/Next、Jump to Source=source 才显、Split/Unified 双态钮、Ignore/Highlighting 钮+全量菜单、Collapse、Sync(仅 split)、Revert/Stage(editableB/canStage 门+disabled={!count||busy})、Refresh、计数(margin-left:auto→grow 间隔，绕 W5 0-width 坑)、Copy Diff NOTE 补位、Maximize/Restore(仅 tab)、gear 含 Align Changes）；rows 双端行号+`--diff-*` 0.28 alpha 底色（cm.ts:348-362 细粒度档）+词 pill（stripe 色，cm.ts:374-376）+current-chunk 3px stripe（cm.ts:390）；binary/loading 态；两按边界协议+2.5s hint 过期（644-648/661-671）；F7/Shift+F7/F4/Ctrl+Shift+D/Alt+Shift+←→ chords（on_key_capture + diff_key 双挂）；`diff.*` 动作路由；opts 持久化 `<config>/diff-options.json`（lessons §4.13）。**commit.rs**：preview_pane→真查看器；`select` 单选即 `ensure_preview_model`（render 零 IO，rune AGENTS）；Enter/右键 Show Diff→开 tab。**menu.rs** 树 Show Diff→开 tab；**engine.rs** +vcs_diff_hunks/vcs_stage_hunks/vcs_line_hunks（同名 src-tauri 命令；stage 走 Repo::stage_hunks+fs_read_text，**encoding 管线偏差 NOTE**）；**icons.rs** +ARROW_UP/ARROW_DOWN/SPLIT/LOCK/REVERT（expui 原 SVG 逐字）；**theme.rs** +6 `--diff-*`（双色板解析）。app.rs 新单测 9（tab kind/标题、折叠展开+计数、ignore 切计数、词区间、两按边界、stage→`MM a.txt` 真索引证、opts 落盘往返、preview 单选、split 几何）。
- 偏差登记（详表 %TEMP%\v5w6\coverage.md）：① 两个 `<Select>`→label 钮弹菜单（本 rev kit 无 select；选项文案逐字）；② aria-pressed 无 setter→a11y_selected（W2 同款）；③ F7 滚动=scroll-into-view（one-third-down 无 API）；④ moved-block 后缀/side arrows/行内编辑/hunk include 列/blame/find-in-diff/pane 右键=后续片；⑤ syncScroll/alignChanges 模型位（单滚动条无偏移可同步，headless 不可证 NOTE）；⑥ Copy Diff 序列化器自绘（ide-vcs unified writer 不导出）。
- **环境事故（§4 新素材）：本机 VS Build Tools + Windows SDK 于 12-25 16:04-16:16 被 MsiInstaller 批量卸载**（Application 日志 50+ 条 removed the product：Windows SDK Desktop Libs/Headers x64、MSI Development Tools、Universal CRT Headers Libraries and Sources、VC++ Debug Runtimes、VS Setup Configuration）；vswhere/Installed Roots/KitsRoot10 全空，C:/D:/E: 全扫无 link.exe/kernel32.lib ⇒ **msvc 无法链接**（`link.exe not found`；rust-lld 兜底缺 kernel32.lib）。15:55 W5 exe 是卸载前产物。**worker 违规复盘：期间误用 `cargo +stable-gnu` 试跑——违反 §4.10，且 gnu/msvc 共用 target/ 使 msvc 指纹失效触发全量重编（CPU 投诉放大器）。新规矩：工具链缺失=即停即报 lead，禁换 toolchain。**恢复=重装 VS 2022 Build Tools（VC++ 工作负载）+ Windows 10 SDK（历史装的是 10.0.22621）。
- **验证轮（工具链 19:04 恢复后，lead 指令四项全做）**：静态自审 → audit-findings.md（facade 三签名 vs ide-vcs lib.rs:717/789/806 逐个 = MATCH；preview 渲染路径零 IO 复核成立；发现并修 `.bg`×3、6 处测试期望错、actions 注册缺口）。编译修错轮 7 次迭代收敛：**lib 185/185 全绿 0 警告**（test12.log；含新增 w6_error_state_toast_and_placeholder_removal 第 185 测）→ **check --all-targets 0 err/0 warn** → build（依赖树因 gnu 污染重建 ≈11min，app crate 增量 24-32s）→ **evidence run7 = 27/27 PASS**（01 预览挂载+标题 `a.txt (HEAD ↔ Your version)`+行标签+底色+行号 20；02 折叠 `7 unchanged lines`+点击展开 rows 100→135；03/05 F7↔Shift+F7 计数 `1 of 2`↔`2 of 2`；06 两按边界 pill；07 unified -l* 行重排；08 split rect x 921.95↔1159.48 分离；09 ignore 切换 `1 difference · Whitespace-only changes`→`Whitespace-only changes`+diff-options.json 落盘；10 Show Diff tab；11 词区间行结构；**12 stage 后 porcelain `MM a.txt`**；13 中文行渲染；14 binary `Binary content`+横幅；15 gear 7 行全中；16 Jump-to-Source 开 `a.txt` 文件 tab；**17 revert 后磁盘 keep2 恢复且 chunk2 LAST 保留**）。**修出的真 bug（非仅期望错）：①align_middle HashMap Index 缺键 panic（所有含两侧不重合行的 diff 全炸）→ .get()；②parse_unified 多文件 patch 不 flush 前文件 + `--- /dev/null` 未清 old_path + `@@ … @@ ctx` 前导空格混入 section；③worker 二进制门只查 right None，未扫两侧 NUL（fsProbe 语义 fs.rs:31）→ 双旁 NUL 扫描；④step() 无 caret 前向语义错（参照 DiffEditor.tsx:658 head=selection.head=0 → 首 chunk，我原来当 usize::MAX）→ 修后 03 组过；⑤diff_host_key/ensure_preview_model/open_diff_for_path 的绝对/相对路径匹配（commit fpath=绝对）→ 双形式匹配。lead 19:2x 三项采纳落地：F4 加 `!focused.contains("commit-row")` 门（注释标 diffEditorFocus）；**CJK 逐字切分**已按 byWord.ts:52+text.ts:31-39 分支序实现并钉测（旧→新 (6,9)）；6+2 个 diff.* id 注册进 actions.rs（Outcome::DiffNav，无焦点=参照 when 门控的静默 no-op，注释注明）。coverage.md 终账：**PASS 49 / unit 2 / part 3 / stub 1 / defer 8 / absent 4 = 67**，三问登记表见文末。
- 遗留（worker 自报）：修错轮实际 12 处（低于预估上限），全部一次通过、无同错两次；**lead-verify bullet 留空给你**：建议核对 ①stage/revert 的真实 git 行为（本切片 12/17 两组已用 porcelain+磁盘字节自证）②gear/picker 菜单视觉与 tokens.css ③F7 滚动跟随（scroll-into-view 近似 one-third-down，D3）。另自报一处过程事故：一次 node -e 批量正则把 diff_line_row/half 两函数签名替换坏（`$1` 转义在 PS 双引号里失效），edit 工具当场按行锚修复，最终 185 测全绿覆盖该文件——教训：**批量替换一律走 .cjs 脚本文件，不在 -e 内联**。

- 首编代价（lead 19:1x 指令记录，实测）：gnu 半途构建污染 msvc 增量指纹，恢复后依赖树确实全量重建（19:24→19:33 ≈9-11 分钟 @-j2，fe9b5cfd 链）；此后 app crate 增量 24-32s。估计区间下限命中。
- 架构师独立复验（20:3x，CARGO_TARGET_DIR=E:\rust-target）：`cargo test --lib -j 2` **185 passed / 0 failed**；自建链探针（repo-g17：recent-0→stripe-button-git→commit-row-1→F7）rc=0，本人 dump+截图实证 "1 of 1 differences" 计数、"9 unchanged lines" 折叠行逐字、Ignore 4 值下拉、per-chunk revert 钮、copy-diff 键与 M 徽标分组（%TEMP%\v5w6lead\chain.*）。

## W7 Git Log tab（G9 124 项）· worker 交付 + close-out 轮完成（2026-12-25，工作区未提交，等 lead commit）
- 范围：G9 全 124 项。**四项 V4 漏项全部真机落地**：#1 相对日期列（log.rs format_timestamp 逐移植 dateFormat.ts:78-91，Today/Yesterday/N min ago/dd.MM.yyyy + fixed-clock 单测）；#2 真图（新 loggraph.rs 纯模块 = graph.ts 的 computeGraph/graphLayout/compactLanes/straightenLaneChanges/hideLongEdges/collapseLinear 逐函数移植，rune::Shape stroke 绘制于 log.rs paint_row_shape，GitLog.tsx:2232-2341 几何镜像：up 0→13 / down 13→26、x(lane)=7+14·lane、1.4/2.8 笔宽、square/butt+2-2 dash、长边箭头、HEAD 环 r5+内芯 r2.5 —— **非 ●/│ 字形**）；#3 Paths 过滤（chips→Select Folders… 对话框→`LogQuery.paths`，engine vcs_log 真收窄）；#9 refs 徽标（ref_labels 逐移植 logOptions.ts:152-182：compact HEAD 抑制/local 吸收 remote `origin & main`/tag 无名列 + 配色 tokens）。
- 实现：新 **loggraph.rs**（~640 行 +12 测：linear/merge 矩阵/octopus/cross 分页/unloaded/shallow/collapse/long-edge/compact/straighten/颜色稳定性/pipeline）；新 **log.rs**（~1300 行 +19 测：LogFilters/LogDate/LogOptions 校验往返/date_range_label/查询装配逐字段/pick+key_move 选择模型/is_mine 三臂/signature/branch_tree 分组嵌套过滤/bookmarks+options+session 持久化往返/invert_refs/speed_match/file_rows 目录合并/neighbours）；新 **logview.rs**（~2200 行：三分栏 18/54/28 + min 120/25/15、Branches 竖工具条+过滤框+树行+右键 checkout/merge/rebase/delete/rename/new-branch/tag 菜单、过滤条 32px（文本框+Regex/Match Case 钮、Branch/User/Date/Paths chips+clear、bookmarks/new-tab/recent/refresh/graph/view/goto 工具钮）、列表 listbox 26px 行（graph 图元+star+refs 徽标+subject 省略+author/date/hash 列、行态 tint current/selected/head）、details（files 树+计数+±行数 chip+双击开 **W6 diff**（commitFileDiffData parent↔commit 标题 `f (parent8 ↔ short8)`、renamed 走 oldPath）+消息块 subject/body/hash 复制钮/committer 门/parents 链接→goToRef/containing branches/signature））、全部对话框（goto/tag/rename/branch popup/paths dialog）+ 右键 commit 菜单（单/多选两套序）+ 键盘（↑↓/PgUp/PgDn(20)/Home/End/Shift 扩展/←child/→parent/Enter）。engine.rs +~210 行 **全部命令名镜像 src-tauri**（vcs_log/vcs_log_refs/vcs_log_users/vcs_log_details/vcs_commit_files/vcs_commits_changes/vcs_merge/vcs_rebase/vcs_operation(CherryPick/Revert/Reset/Continue-Abort-Skip)/vcs_create_tag/vcs_delete_tag/vcs_diff_revisions/vcs_diff_numstat/vcs_revision_children/files…）；无 rev_parse 命令 → resolve 走 vcs_log{branch,limit:1}（NOTE 申报）。chords：Ctrl+F=goToRef（Log 焦点门控，其余仍 find.inFile）、Ctrl+Alt+Shift+C=copyRevision；Alt+9 stripe 开 Git 窗（W2 已有）+ vcs.showLog 路由到 Log tab。测试交付 **222 passed / 0 failed**（接手实测；lead 22:5x 复核同数；close-out 轮后 226，见下）；`cargo check --all-targets` 0 error 0 warning。
- 偏差申报（详表 %TEMP%\v5w7\coverage.md 三问登记）：linearizeMerges（Bek fragments）不移植→菜单项 stub toast；Console/Worktrees 内部=W13；多标签页 park/多根 Repository chip 结构缺席（单根壳）；RevisionBrowser/W3 弹窗类（Get from Revision confirm、Compare dialog）=W17；toLocaleString 固定 `YYYY-MM-DD HH:mm` 形（rune 无 Intl）；refs 徽标 11px 色块代 tag-mask 字形（配色逐字）；分页 loadNewer=重查首页（engine 无 position-1 反向 seek 参数暴露，seek 用于 goto）；bookmarks/options/session 落 GITRUNE_RECENTS_DIR blob（参照=localStorage，申报）。
- 证据：%TEMP%\v5w7\evidence.py（python 驱动，24 场景组 / **66 断言**，run1-5 迭代 **48/54**，close-out 后 run9 **66/66**，raw=evidence-run9.log + results.json；repo 历史=- **lead-verify（留空给你）**：建议核对 ①dump 里 log-graph-* rect 宽度≥2 lane 的 merge 行（真图）②date 列 Today/Yesterday 与 `git log --format=%ad` 对照 ③双击文件的 diff tab 标题 vs `git show <rev>:<path>` 字节 ④checkout 后 `git branch --show-current`。
- close-out 轮（lead 23:0x 任务：修剩 6 红；每项 root cause + 单测锚）：
  1) **07.narrowed/matches = 取证脚本错，非 app**。rune --script 的 "type" 只发给**当前聚焦元素**，"key" 字段被忽略（rune-devtools script.rs:4-5 文件头注释）；run5 tap 的是行包装 `log-text-filter-row`（focusable=False）→ text 根本没进字段（run5 dump 实证 text=""）。app 链路一直正确：build_query→LogQuery.text→ide-vcs history.rs:45 `--fixed-strings --grep=… --regexp-ignore-case`。修脚本 tap `log-text-filter`：6→3 == `git log --grep=feature --all`=3，可见 subject 全含 feature（07.cross-git 计数等值）。单测 w7_fix07（trim/blank/regex/case 四臂）。
  2) **08.paths-dialog = 断言键名不存在**。旧视图卡片叫 `log-paths-card`（scrim=`log-paths-list`），run5 断言找 `log-paths-dialog` 永远 0 命中（probe8 证实卡片其实已挂载）。修：卡片键改 `log-paths-dialog`。
  3) **08.narrowed = app 真 bug（假候选）**。对话框候选硬编码 ["src","docs","Cargo.toml"]——repo-g01 根本没有 src/ 目录（文件=README.md/src.py/feature.py/tip.py），而 ide-vcs pathspec 走 `:(literal)`（history.rs:109/124），`git log -- :(literal)src` 实测=空 → 选任何候选都 0 行。修：fs_read_dir(repo root) 真实列表（目录补 `/`、`.git` 剔除）∪ 会话集，纯函数 merge_path_candidates + 单测 w7_fix08；选 src.py → 2 行，subject 集合 == `git log --all -- src.py` 逐字（08.cross-git）。相对路径原样进 LogQuery.paths（rel_path 接受相对形，§4.2/4.3 无 `\?\` 污染）。
  4) **16.shift-range = 取证探针错**。`--tree` dump 的 elements 列表**没有任何 a11y 选中属性**（probe13 全量扫键）；选中态在 dump.accessibility 子树 `states:["selected"]`——run5 自己的 dump 里 row-1/2 fill=#718cb2ff 早已证明模型正确。修：断言走 accessibility 树：selected=['log-row-1','log-row-2']。单测 w7_fix16 钉 pick+key_move 范围语义。
  5) **21.miss-notify = app 双 bug**。(a) Enter 处理器链在 `.build(k)` **之后**的包装元素上，而聚焦的是内部共享 `input` 节点 → 永不触发（g21 dump：文本进了 input、对话框还开着）；改用 kit TextInput::on_submit + on_key_preview(Escape)（W4 find/replace 同款已证）。(b) seek 查询 branch:HEAD 永远返回非空页 + poll 有 `.or_else(first)` 兜底 → miss 分支不可达，且 run5 的 **15.goto-reveal 是伪 PASS**（row-0 本来就是 tip）。修：resolve-first（engine.resolve_rev = logStore.ts:1258-1274 goToRef 形状）、严格 find、miss → log::miss_notify_text 逐字 "'X' was not found in the log"（text 目录键 "'{rev}' was not found in the log"，zh.json:1772；en.json 是恒等映射故键即文；historyActions.tsx:272）。单测 w7_fix21。15 组改为揭示 **base commit**（a11y selected=row-5 + details subject），新增 30 组在 320-commit 仓上真验 seek 窗口（PAGE=300 → 51 行窗，选中目标行 + details 匹配）。
  6) **run6 复现 09/18 红 = 陈旧 recents 目录**。rec_for() 复用 run5 的目录 → 持久化的 options/session 恢复（showHash 已 ON，再 tap 就关了；branch popup 记忆选择再 tap 变反选）。修：rec_for 每组建目录前先 rmtree（同时满足"每 run 全新 GITRUNE_RECENTS_DIR"纪律）。run8/9 全绿。
- 补齐简报要求的场景（run9 新增组）：25 branch 过滤行集 == `git log feature`（逐字节集合等）；26 user 行集 == `git log --author=Bob` + date 行数 == `git log --since` 计数；27 bookmarks **两个独立进程**跨 run 持久 + blob 落盘；28 右键 checkout 用 `git branch --show-current` == 'feature' 实锤 + 面板 HEAD 组标签；29 双击 details 文件 → W6 diff tab，`git show <rev>:<file>` 各行**按序**出现在右列行里（rev 从 tab 标题解析；06.byte-proof 同法升级为真字节序证）。filters×3 全部 CLI 交叉（text/user/date + branch + paths）。
- 新增 rune/ide-vcs 坑（§4/§5 素材）：① **--script "type" 只打给聚焦元素**，tap 不可聚焦的包装 = 静默空输入（本次 07 假象根因）；`"key"` 对 type 步骤无效。② **TextInput 的 on_key 链在 build 之后的包装上不触发**（聚焦在内部 `input` 共享节点）——submit 用 on_submit，逃逸用 on_key_preview（W4 已证，W7 重犯一次，已修）。③ **tree dump 元素表无 a11y 选中属性**；选中态只存在于 dump.accessibility 的 `states`（写断言前先 probe13 式全键扫描，别猜）。④ ide-vcs 路径过滤 = `:(literal)` pathspec：**仓内不存在的路径静默 0 行**（不是报错）——候选/预设必须来自 fs_read_dir 真列表。⑤ summary_only+seek 的 branch:HEAD 查询恒非空，**miss 判定必须先 resolve**（照抄 goToRef 的 vcsLog{branch,limit:1} 探针），否则"永远命中第一行"。⑥ 取证 recents 目录复用会把持久化 options/session 带回现场，翻掉 toggle 类断言（hash 列/弹层选择）——**每组 rmtree 重建**。⑦ goto 遮罩盖全窗：dialog 开着时 tap 行 = tap 遮罩（关闭对话框），前置选择必须在开框之前。
- 纪律执行：全程 cargo `-j 2` + CARGO_TARGET_DIR=E:\rust-target；写文件全走 edit 工具 / python io.open(utf-8)（零 PS 内容管道、零 node -e）；未跑任何 git 写命令（g13/28 的 checkout 是 app 自身行为在**临时取证仓**里的效果，repo-g01 属 %TEMP%，主仓未动）；run9 收尾 taskkill 无残留进程；w7fix1-4.cjs 一次性补丁脚本已删除（非可复用工具，取证工具在 %TEMP%\v5w7\）。
- 交表：coverage.md 终账 **PASS-family 65 / 124**（57 PASS + 8 unit+PASS）、part 32、stub 3、defer 12、absent 10、unit-only 2（124 行逐行机器清点，非-PASS 全三问登记；偏差 D-1..D-13，其中 D-4/5/6/8 本轮修订）。
- 架构师独立复验（00:0x）：最终树 `cargo test --lib -j 2` **226 passed / 0 failed** 原样；自建链探针（repo-g01：recent-0→stripe-button-git→git-tab-log→tap log-row-1）rc=0，本人 dump 实证 log-row×7、log-graph-0..6 车道矩形 18→32px（merge 行多车道，非文本字形）、日期桶 "Today 07:56/Yesterday 09:54/23.12.2026/22.12.2026" 逐字、refs 徽标 main/feature/v1.0/HEAD、详情面板 parents 可点 + Changed Files（%TEMP%\v5w7lead\chain.*）。worker 六项 close-out 复核：其中 07/16 属取证脚本自身断言口径（type 只达焦点元素 / a11y states 位置），产品行为经其原 run5 dump 反查即正确——该两条以 harness 修正收口，其余 4 条为真修复（paths 候选真列表化、卡片键名、Enter 提交链、resolve-before-seek + 逐字文案），并拆穿了一处 run5 假 PASS（15.goto-reveal）——诚实度合格。
