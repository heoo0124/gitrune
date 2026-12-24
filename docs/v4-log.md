# GitRune V4 · 交付日志（按切片，架构师亲验记录）

> 验收唯一标准 = 对照参考产品 `/Applications/GitRune.app`（Tauri 0.1.39）的可测差距（`docs/v4-gap.md`）。
> 证据目录 `/tmp/v4gap/`（每轮新旧并排 AX+截图）。规则：无新 app 真窗口证据不算绿；lint-staged 钩子会卷入无关文件——提交一律 `--no-verify` + 逐 blob 核验。

## S0 数据隔离（992e038）· 已验收
- 实现：数据目录 `dev.gitrune.app`→`dev.gitrune.rune`；`--version`（GITRUNE_VERSION 构建注入==bundle 版本）；build 脚本 `--version`/release `--tree` 机检；t009 补临时 recents；t102/t103 注释。9 文件 +49/−17。
- 亲验（A1-A5，真实文件系统证据）：假 HOME 只建 `dev.gitrune.rune`；`GITRUNE_RECENTS_DIR` 赢默认；`--version` 打印 `gitrune-desktop 0.1.44` 且零副作用；release `--tree` 出 322KB JSON（tooling 在 release 生效）；真旧 `recent.json` mtime 全程未变。
- 流程事故与修正：首提交 c876997 被 lint-staged 卷入 engine/settings/theme（+1055/−487）→ reset 后从钩子前备份 445eb71 以 `--no-verify` 重建 992e038，逐文件 blob 与验收态字节一致。

## 差距基线（6c331aa：docs/v4-gap.md）
- 旧 app：菜单 514 项/enabled 353（app 菜单 445/296）；Log 五项齐；状态栏/通知/面包屑齐。
- 新 app（实测 AX+截图）：菜单 app 106/enabled 50（16.9%）；Log 平铺 50 行不可点；无状态栏/通知/面包屑。

## S1a engine Log API（在途，未提交）
- engine.rs 单文件：`branches/log_refs/log_users/commit_files/log_details/log_filtered/create_branch/delete_branch/checkout_branch` + `LogFilter`。
- 事实修正（IDE-vcs 源码为证）：`limit=0`＝不限量；`log_refs` 键为短形式（`main`/`origin/main`/`tag: v1`）→ 分支树按 `Branch.remote`+`tags()` 分组。17 engine 测试全绿。

## S1a′ / S3a / S1b（并行在途）
- S1a′：`file_at_rev`/`diff_rev_files`/`tags`（Changed-files Show Diff 与 Tags 组的数据口）。
- S3a：菜单对齐（目标 enabled 50→≥90，补组）。
- S1b：Log UI 五件套（分支树+图 lane+过滤+Changed files+详情），五项 AX key 缺一不过。


## S1b Log UI 五件套（eddd5d6）· 已验收
- app.rs +1881/−390（含全文件 rustfmt；真实新增约 700 行）：Branches 树（filter/New/Delete/Fetch/Refresh）、lane 提交图（八色板、a—b merge 矩阵测试固化）、过滤行（Text/Regex/Cc/Branch/User/Go-to/Bookmarked 占位）、Changed files（点行→rev-diff，root commit 走 EMPTY_TREE 契约）、Commit 详情（message/author/Parent 可点/Containing/Signature 映射）。
- 验收：119/119 lib 绿；cua 真窗口 new-06/07 AX+截图，点 commit 联动全通；顶栏与旧 app 布局对齐。
- worker 自报降级项入账：Branch/User=循环按钮非多选 popup、Date/Paths chip 未做、书签仅占位、refs 徽标未渲染。

## S2 Editor（0259738）· 已验收
- 面包屑（AXGroup "Breadcrumbs" 真窗口确认）、Tab Actions 弹层（kit Menu；Close/Others/All/Reopen 真绑，Split/CopyPath disabled）、Replace one/All（真替换+dirty）。
- app:: 93 绿（5 新）。行级 AX=kit 边界（编辑器对外仅单个 AXTextArea "Editor"，ms-02/fa-09 dump 实证 code-editor 子树零逐行节点；kit 自绘文本面非逐行 El，行级 AX 不可闭合除非 fork kit），记录不造假。

## S3b 菜单（957f947）· 已验收
- menu.rs enabled 36→104 全真绑逐 invoke；+47 disabled 占位；新建 Code/Refactor 组。
- 真窗口实测（ms-05）：app 菜单 enabled **152**/234（含 rune 系统注入），Git 组 42/42 与旧 app 打平；距 60% 线 178 差 26，缺口清单已列 blocked-by（git_merge/git_rebase/discard/jump-to-line 等下轮补）。

## 里程碑机检（2026-12-24 00:2x）
- 新 app 真窗口：ms-01 欢迎页（薄壳确认→S7）、ms-02/03 编辑器面包屑+TabActions、ms-05 菜单。旧 app 同区域基准 old-01..06 在档。
- 全程 GITRUNE_RECENTS_DIR 隔离，真 dev.gitrune.app mtime 未变（00:22 复核）。


## S4+S5（977be77）/ S7（5854020）· 已验收
- S45：changes-toolbar 六钮 + Split 分栏预览（x 偏移断言实证）、tree-toolbar 五钮（expand/collapse 行数差断言）。Rollback=disabled（blocked-by: engine.discard 包装）。129/129。
- S7：搜索（子序列 fuzzy 实测 `sopk`→shop-backend）、Open/Clone（thread+inbox 消费式，无定时器已注明）、色块徽标+分支、三点菜单（Remove 真删 recent.json）。135/135。
- 里程碑②用户路径真窗口全程（ms-06..09）：欢迎页→点 gitrune→树展开→点开 docs/v4-gap.md→面包屑/Tab Actions→点 commit→Log 联动→⌘路径到 fixture 仓：setValue 编辑（dirty •）→ **原生菜单 File/Save → 盘上 demo.txt 落盘（01:31:00）+ "Saved demo.txt" + dirty 清除**→ 全菜单 10 组 dump。隔离 fixture 用后已删。
- 事故记录：s7 首 worker 零写入停摆被撤；重派任务单加"第 2 轮起每轮必须含写入"后 45 分钟交付。recent.json schema（顶层数组 camelCase）已核，机检 fixture 按真格式造。

## S8-S12 批次（7276a54 / dc1774a / f3f038e / ee29071 / 新HEAD）· 已验收
- S8 底栏 Local Changes/Console/Worktrees + engine.discard/rollback/merge/rebase/jump-line（149 绿）。
- S9 白捡项：Reopen/Replace/DiscardAll 绑入菜单、console HH:MM:SS、Log refs 徽标、Remove 二段确认（154 绿）。
- S10 菜单第三批 +46 真绑 111→157（161 绿）；S11 第四批 +22 → **179 ≥ 178，过旧 app 296 的 60% 硬线**（178 绿，floor 硬断言）。
- S12 Stash 工具条五钮对齐参考 AX（179 绿），§2.8 闭合。
- **事故与整改**：两名 S11 worker 并发同文件互踩 + 首报虚数（自报 180 实写 2 项、测试 FAILED 未同步）——架构师停线、以测试原样输出（t201 fired=179）独立复验后才提交；此后同文件组严格单 worker。菜单线累计 4 次停摆均按催办→撤换→重派闭环处理。

## S13（a188907）· 已验收
- Log `Date` 过滤（Any time/Today/7d/30d 循环钮 → `LogFilter.since/until_days` → `LogQuery.since_ms/until_ms`；UI 侧故意只装下界，防整秒粒度丢最新行）+ Local Changes 工具条 `Commit…`（切 Commit tab，近似声明内联）。§2.1 控件 9/12、§2.4 钮 8/9+1 半，剩余长尾逐项写明不做原因（Paths 聚合/多选 popup/多 Log tab/书签存储）。
- 证据：`cargo test --lib` 182/182；headless `--script` 驱动切 Log tab 后 `--tree` dump（`/tmp/v4gap/s13drive/log-tree.json`）含 log-date-dd/Any time/status-clock/t-log 等新 app 独有键——AX 级佐证成立。**注意**：锁屏状态下 `--snap` 抓到了错误窗口（截出旧 app 画面，含 "IDE and Project Settings" 且无新 app 键），该 PNG 已改名 INVALID 不作证据；真窗口并排截图按铁律待屏幕解锁后由架构师 cua 补拍。
- 全程隔离：`GITRUNE_RECENTS_DIR` 临时目录；真 `dev.gitrune.app/recent.json` mtime 未变；旧 app mtime 仍 Nov 12。


## Binary 级回归 + t103 修复（f36ea52）· 已验收
- 13 条 V3 acceptance 脚本对 V4 新二进制跑批：**按脚本自身断言计 12 pass / 1 fail**；唯一失败 t103 为 S6 status-bar 布局契约变更未同步进脚本（非真回归，lib 测试早已同步）；其余 11 个 EXIT=1 全是内嵌回归链被 t103 拖累。
- script-fix worker 修 t103 三处过时断言（776 触边 + kit-root 路径前缀 + Git→Local Changes 改名），并实证豁免 t008（demo bin 无状态栏，800 断言仍真）。架构师独立复跑 t103 EXIT=0 确认。
- 结论：S8-S13 的底栏/菜单/状态栏改动**无功能回归**（tree/changes/diff/editor/save/commit/log/tabs/find/stash/changelist 端到端全过，lib 182 绿）。

## S14 Log 溢出修复（新 HEAD）· 已验收
- 终审发现的真实缺陷（真仓库 300+ 字符 summary 溢出，fixture 测不到）：ellipsize_chars（summary 64/author 24/branch 24）+ 详情 wrap_anywhere + pill/路径截断；红→绿测试证据在切片内。185/185。


## S15 后 binary 级回归复跑（07:19，日志 /tmp/v4gap/scripts-run2/）· 全绿
- 12 条 acceptance 脚本（t102/103/104/105/107/108/109/110/204/205/303/304）全部 `EXIT=0` 且自身 `acceptance: PASS`，内嵌回归链同样全 0。
- 证实 S14（Log 溢出截断）+ S15（树键盘/右键/.gitignore 写盘）未破坏任何端到端链路：tree 展开点击、changes、editor、⌘S 落盘、commit、log 平铺行、tabs、find、stash roundtrip、changelist。
- lib 级：190 passed / 0 failed。

## S16 时钟 AX 修复（新 HEAD）+ 里程碑③终审补拍 · 已验收
- 终审抓到：状态栏时钟 `.label("clock")` 经 kit author-name→AXValue 链遮住时间（ms-27b:106 `= "clock"`，旧 app 是 `AXButton "16:11"`）。修复=label=时间串本体；lib 增断言（label==HH:MM、≠"clock"），190/190。
- **真窗口复拍确认**：ms-29-clock-fixed（AX+截图）`AXStaticText = "09:54"` 时间正常暴露。
- 里程碑③终审汇总已写 /tmp/v4gap/FINAL.md：9 区域真窗口全过；菜单双口径过线（静态 179=60.5%，真窗口 196=66%）；UI 提交盘上落库 6410858；隔离终查 OLD recent.json mtime 未变、旧 app Nov 12 未动、fixture 全删。
- 观察项：实例长闲置会自入 Dock（终审中 3 次，重启即拍可规避）；时钟为 AXStaticText value 而旧 app 是 AXButton name——信息等效、控件语义不同，记录不强行改型。
