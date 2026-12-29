# docs/v5-evidence/journey-release · release 构建全程用户动线复跑（2026-12-29）

> **首次在全量 hf2–hf9 之后的 release 构建上跑通用户 10 分钟动线**（新纪律 v5-lessons §4-15：
> 异步/UX 回归必须在 release 上跑）。exe = `E:\rust-target\release\gitrune-desktop.exe`，
> mtime **2026-12-29 19:02:44**（与 hf9 终账 gates 行同一枚；全程未重编、未改名、未触碰镜像锁）。
> 结果 **61/61 PASS**（results.json），无一处产品 FAIL。

## 动线（分段短进程，共享同一 GITRUNE_RECENTS_DIR=rec-journey）

| 段 | 场景 | 关键断言（全绿） |
|----|------|------------------|
| J1 | 欢迎页 → tap recent-0 → 工作台 | recent-name/branch chip（txt 道）、tree 行、status-clock HH:MM、branch-widget=main、stripe 四钮 |
| J2 | Git 窗 → Log tab → **零后续输入静置到 dump** | ≥8 log-row + 8 graph 车道 + 主题逐字 + 日期桶 `4/10/14/22 min ago / Today / Yesterday / 25.12.2026` + refs `branch main/feature / tag v1.0`——**hf9 唤醒道 release 端到端首证**（末事件 t≈9.9s，行在 t=12 已 adopt，无 Escape/jiggle） |
| J3 | log 详情文件行双击 → diff tab | toolbar/body/labels 挂载、`1 difference` 计数、双端行号 gutter、tab 标题 `(does not exist) ↔ hash` |
| J4 | 树双击 README → 编辑器 → 打字 → Ctrl+S | caret 12:3、脏标 `editor-tab-dot-*`+标签圆点 → 保存后消失、磁盘字节 +2B 且 = 原文+ZZ（python sha 对账） |
| J5a | Ctrl+K → 键入 → Commit | 面板挂载且 input 焦点、行 auto-checked、`git log -1 --format=%s` 逐字、porcelain 干净、气球 `1 file committed: …` 在无输入窗内 adopt（fps 960 段）、notifications.json 落档 |
| J5b | Ctrl+K → 清框重键 → Expand All → 组勾选级联 → Commit | 未跟踪 new.txt 经组 checkbox 级联 checked、`git show --name-only` = loose/new.txt、porcelain 全清、文件字节不变 |
| J6 | 新进程回看 Log + Refresh | 两枚 journey 提交置顶、`Moments ago` 桶、HEAD refs 徽标、≥10 行 |
| J7/J8 | 附录 | Stash 空态 `No stashes`、⋮ 菜单 Move To<Resize<Maximize<Hide（hf5 序）、fetch 气球/badge adopt、console 行挂载、欢迎页渲染 |

## 诚实申报（harness 口径，非产品问题）

1. **`--tree-at` 是单旗逗号列表**（rune args/values.rs：`a.tree_at = parse_tree_at(...)` 直接覆盖）——重复旗只剩最后一个。首两轮 dump 全空即此因，已在驱动里改逗号单旗。
2. **同键双树**：Commit 模式树与 Git 窗 Local 树都发 `commit-row-N`；取**首次出现**（带 checked 态的 Commit 树先渲染）作断言源。
3. **提交段 fps=960**：240 下 commit job 的 adopt 落点太晚、10s 气球窗错过首帧 settle——与 hf9 R13 同机理（虚拟时钟≠墙钟），非产品差。
4. **welcome-version 显示 0.1.0** = `CARGO_PKG_VERSION`：release 构建未注入 `GITRUNE_VERSION`（lib.rs:60 文档道），产品级 NOTE，交 lead 定夺是否入发布脚本；本轮断言只要求「非空渲染」。
5. 演示仓 `.gitrune/` 由 app 自写，seed 时预建 + info/exclude 屏蔽，避免动线中途行序漂移（practice3 实测会挤掉 tree 索引）。

## 文件

- `results.json` — 61 断言机器账（exe mtime / pids / bytes 表 / git 终账内嵌）
- `journey_rel.py` — 主驱动（practice|final 双模，ASCII，python 3.8 跑通）
- `run.log` — final 轮完整输出（UTF-8 LF）
- `stage-trees.json` — 各段 dump 的裁剪键表（keys/texts/labels/关键 rects）
- `j2-log-loaded.png` `j3-diff.png` `j5c-commit-panel.png` `j6-review.png` — 四张代表帧

## 纪律

- Popen 只 wait/taskkill 自记 PID（13 个，见 results.json `pids`）；用户窗 **21796 全程未碰**；主仓 `E:\AIProjects\gitrune` git 写 **0** 条；src 改动 **0**；release exe 未改名未杀进程（未遇镜像锁）。
- 演示仓 = %TEMP%\v5jr\repo（脚本自建 8 提交含 merge + tag v1.0 + feature 分支，author heoo0124，autocrlf=false）；v5w7\repo-g01 已被 TEMP 清理（LOSS REGISTER 在册），按任务书走 fresh git CLI init 后备路径。
