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
