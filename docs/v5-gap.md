# GitRune V5 · 屏幕级差距清单 v2（docs/v5-gap.md）

> 生成：2026-12-24 22:5x，架构师。参照 = `main` 分支 Tauri 产品（前端源码即规格；0.1.36 实机截图仅作抽查核对）。
> 逐项证据（1733 条，每条带 file:line + kind + shortcut + ipc + when 规则）在 **`docs/v5-gap-data/*.json`**（21 屏，本表每行引用之）。
> 新 app 列现状基于 scaffold `7e43941` 的 `--tree` dump 实测，非推测。
> 出口标准（每切片）：该屏 `v5-gap-data` 全部 items 的字段集 diff 为空，或逐条写明豁免（三问模板见 v5-lessons §1-5）；新 app 证据 = `%TEMP%\v5gap\<屏号>-{tree.json,snap.png}`。

## 总表

| # | 屏 | 参照项数 | 新 app（scaffold 实测） | 差 | 切片 |
|---|-----|--------|--------------------|------|------|
| G1 | 欢迎页 Welcome | 59 | 半（骨架已有） | search/open/clone 钮/recent 行/welcome-* 键已在 scaffold；缺分组行、行三点菜单、gear 菜单、色块徽标、分支 pill、trust、New Project、Manage Projects、排序 | W1 |
| G2 | 工作台窗体结构 | 106 | 新无 | 40px 自绘标题栏、面板顺序/尺寸/splitter、工具窗 header/stripe、命令面板(双 Ctrl)、标题格式全部未做 | W2 |
| G3 | 顶栏三下拉+菜单条 | 37 | 新无（V4 漏项#6 在此） | 项目下拉/分支下拉(Update/Commit/Push/New Branch/Checkout)/齿轮下拉(Run Anything/Settings/Theme/Keymap)/☰ 主菜单条/Alt 键唤起 | W2 |
| G4 | 项目树 | 108 | 半（depth-1 静态） | 工具条 5 钮、图标体系(V4 漏项#7)、VCS 颜色徽标、右键 13 组、键盘 type-ahead、Options 弹窗 | W3 |
| G5 | 编辑器 Tab 条 | 78 | 新无（V4 漏项#9 观感） | tab 字段(色点/脏标/pin)、右键、溢出、分栏 splits、reopen | W4 |
| G6 | 编辑器表面 | 51 | 新无（V4 漏项#8） | find/replace 全控件、gutter+blame、面包屑、只读横幅、滚动条规则 | W4 |
| G7 | Local Changes | 47 | 新无 | 工具条全钮+View Options、changelist chips、树分组/多仓、右键、stage/unstage/discard+确认文案 | W5 |
| G8 | Commit 面板 | 60 | 新无 | 消息历史/补全、Commit Options 弹窗、amend/sign-off、提交后态、commit-and-push | W5 |
| G9 | Log 三栏 | 124 | 新无（V4 漏项#1/#2/#3/#9） | 分支树 pane、过滤器(含 Paths/日期/用户/书签)、图 lane、行字段(refs 徽标+相对日期)、详情 pane、右键全量 | W7 |
| G10 | Diff 视图 | 67 | 新无（V4 漏项#4/#5） | 折叠 N unchanged lines、N differences 计数+导航、词级高亮、分栏同步、hunk 操作 | W6 |
| G11 | Stash | 49 | 新无 | Stashes 列表/右键/Apply/Pop/Drop + 对话框文案 | W9 |
| G12 | Console | 27 | 新无 | 每运行块字段(时间/命令/耗时/退出)、流式进度、取消、复制 | W10 |
| G13 | Worktrees | 31 | 新无 | 列表字段/徽标、Add 对话框、prune/open-in-window | W11 |
| G14 | 冲突/进行中操作 | 70 | 新无 | 冲突横幅、3-way 面板、Continue/Abort、操作词表 | W12 |
| G15 | GitHub PR | 106 | 新无 | PR 卡片字段、gh 缺失态、create/checkout、merge box（ide-github 需进依赖） | W13 |
| G16 | 原生菜单（12 组 310 action） | 109 | 新无 | 全量 action id/文案键/加速键/when 规则/契约测试清单已在档；Windows 画在 ☰ 条 | W14 |
| G17 | 键位表（231 项） | 231 | 新无 | intellij-windows 默认键位为 V5 键位基线；on_key 分发+hint 尾列 | W14 |
| G18 | 状态栏 | 20 | 半（仅时钟） | 编码/EOL/缩进/只读/通知计数/操作进度各控件与弹层 | W8 |
| G19 | 通知系统 | 111 | 新无 | toast 解剖/时序/每操作文案模板/Dismiss/Don't Show Again/历史中心 | W8 |
| G20 | Settings 对话框 | 200 | 新无 | 页面树+逐页字段/默认值（200 项） | W15 |
| G21 | 模态对话框 | 42 | 新无 | 22+ 对话框逐字段文案（部分清单，gaps_uncertain 已列未穷举项） | W15 |

## 切片顺序 = 用户 10 分钟动线（开仓→log→diff→改文件→提交→回看）

1. **W1 欢迎页补全**（G1）：动线起点；scaffold 已有骨架，先补齐字段集（分组/三点/gear/徽标/trust）。
2. **W2 窗体+顶栏**（G2+G3）：标题栏 40px 结构、☰ 菜单条、三下拉、双 Ctrl Run Anything（占位可）、通知 stripe。
3. **W3 项目树**（G4）：工具条 5 钮、图标体系、右键、键盘。
4. **W4 编辑器**（G5+G6）：CodeEditor + tabs + find/replace + gutter/breadcrumbs。
5. **W5 变更与提交**（G7+G8）：engine 补 vcs_status/stage/unstage/discard/commit/changelists（对齐 src-tauri/commands/vcs.rs 同名命令）。
6. **W6 Diff**（G10）：含 V4 漏项#4/#5（折叠未变行、差异计数导航）。
7. **W7 Log**（G9）：最重屏 124 项；含 V4 漏项#1/#2/#3/#9（日期列/真折线图/Paths/refs 徽标）。
8. **W8 状态栏+通知**（G18+G19）。
9. **W9–W13** Stash/Console/Worktrees/冲突/PR（G11–G15），按依赖顺序穿插。
10. **W14 菜单+键位**（G16+G17）：310 action 按切片逐步挂（每屏 UI 落地即注册对应 action id + 键位），W14 做终账 diff。
11. **W15 Settings+对话框终账**（G20+G21）。

## Engine 对齐策略

- 参照命令面 = `src-tauri/src/commands/*.rs`（≈216 fn：vcs 81、window 41、app 26、github 14、doc 12、fs 12…），facade **逐命令同名同语义**（scaffold engine.rs 头表已立规矩）。
- UI 每屏切片 = 先补该屏 JSON items 里出现的 `ipc` 命令集，再落 UI——杜绝"先造接口后对齐"。

## 已知豁免候选（待按三问补强后登记）

- Code(64)/Refactor(18)/Build(5)/Run(39) 四组：无对应 IDE 子系统（V4 blocked-by 台账口径，参照侧这些项点击即 no-op——见 native-menus gaps），**V5 先照抄"存在但 no-op"还是不做**，W14 终账时向用户提请裁决。
- remote.*（WSL/容器）四项：参照侧亦 no-op（无注册 action）。
- keymaps 仅 intellij-windows 预设（eclipse/vscode 预设非首波）。

## 证据与工具

- 本清单生成器与 21 份 JSON 附录在 `docs/v5-gap-data/`；重新生成/扩充 = 对 `src/` 增量跑同型提取（每屏一个 bounded worker）。
- 新 app 侧证据一律 `--snap`+`--tree`（v5-lessons §4.12）；对照截图存 `%TEMP%\v5gap\`，关键截图发群（图片通道已打通）。
