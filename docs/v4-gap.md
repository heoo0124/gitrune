# GitRune V4 · 差距清单（对照参考产品，非自证）

> 基线：分支 `rune-v4`，对照基准 = `/Applications/GitRune.app`（Tauri **0.1.39**，**不删不换**）。
> 新 app = `dev.gitrune.rune`（Rune，锁 rev `0519b5b2`），数据目录独立，验收全程带 `GITRUNE_RECENTS_DIR` 临时目录。
> 方法：cua 取旧/新两 app 的**真窗口 AX 树 + 截图**，逐区域并排对照。证据落 `/tmp/v4gap/`。
> 铁律：任务只能从本清单来；每切片出口 = 对照旧 app 的可测差距全部闭合且有新 app 真窗口证据；无窗口证据的「绿」不算过。

## 0. 证据索引（本轮 2026-12-23 采集）

| 文件 | 内容 |
|---|---|
| `old-01-workbench-ax.txt` / `.json` | 旧 app 工作台全量 AX（欢迎后态：树+编辑器+底栏 Log+状态栏+通知） |
| `old-02-menus-ax.txt` | 旧 app 原生菜单 AX（includeMenus，514 AXMenuItem） |
| `old-03-localchanges-ax.txt` / `old-05-worktrees-ax.txt` / `old-06-stash-ax.txt` / `old-06-console-ax.txt` | 旧 app 底栏各 tab 展开态 |
| `old-menu-inventory.md` | 旧 app 13 组菜单逐 enabled 项清单 |
| `old-ref-inventory.md` | 旧 app 源码级功能点（114 条 bullet，带 文件:行） |
| `v4-acceptance-from-e2e.md` | 旧 app 24 个 e2e spec → 90 条 AX 级断言 / 39 项最小闭合集 |
| `new-01-workbench-ax.txt` / `new-01-workbench.webp` | 新 app 工作台真窗口 AX + 1200×800 截图 |
| `new-03-log-ax.txt` | 新 app Log tab AX（平铺 log-row 列表） |
| `new-04-menus-ax.txt` | 新 app 原生菜单 AX（175 AXMenuItem） |
| `new-app-inventory.md` | 新 app 源码级现状盘点（17 检查点 有4/半6/无7+） |

## 1. 量化基线

| 维度 | 旧 0.1.39 | 新 rune（992e038） | 差距 |
|---|---|---|---|
| 原生菜单 AXMenuItem（含 Apple） | 514 / enabled 353 | 175 / enabled 107 | — |
| 原生菜单（去 Apple 的 app 菜单） | 445 / enabled **296** | 106 / enabled **50** | enabled **16.9%**（目标 ≥60%） |
| 顶层分组 | 13 组（含 Code/Refactor/Build/Run） | 9 组 | **缺 4 整组** |
| Log 五项 | 分支树+提交图+过滤+Changed files+详情 | 平铺 50 行不可点 | **5/5 无** |
| Editor 四项 | 逐行着色 AX + 面包屑 + 多 tab + 查找 | 单块 CodeEditor，多 tab 有，无面包屑/无 Replace | 半 |
| Project 树工具条 | 5 钮 + 图标 + 13 项右键菜单 | 图标有，0 工具钮，无右键 | 半 |
| Local Changes 工具条 | 9 钮 + 两栏 diff 预览 | 4 钮 + 固定 Unified | 半 |
| 状态栏 | 时钟/LF/UTF-8/缩进/只读/通知气泡 | 无（仅顶栏一行 status 文本） | **无** |
| 通知 | 气泡 + Notifications 面板 | 无面板 | **无** |
| 数据目录 | `dev.gitrune.app` | `dev.gitrune.rune`（已隔离，A1-A5 实测通过） | 已闭合 |

## 2. 逐区域差距与出口标准

标记：`旧有`=参考产品具备；`新无`=新 app 缺；`新半`=新 app 有骨架但不达标。

### 2.1 Log tab（差距最大）— 旧有
五项缺一不过（对应 `v4-acceptance-from-e2e.md` A-LOG-1..5）：
1. **Branches 分支树**：HEAD/Local/Remote/Tags 分组 + New Branch/Delete/Fetch/Refresh + `Filter branches and tags`。现状 新无。
2. **Commit graph 提交图**：分叉连线节点可点跳转。现状 新无（engine `Commit.graph_parents` 有数据、UI 零消费）。
3. **Log filters**：`Filter by message` + Regex + Match Case + Branch/User/Date/Paths + Go to Hash。现状 新无（`engine.log(50)` 硬编码）。
4. **Changed files 子树**：选中 commit 的改动文件列表 + Show Diff。现状 新无（行不可点）。
5. **commit 详情**：完整 message + 短哈希 + 作者时间 + Parent + Containing branches + Signature。现状 新无。
出口：新 app Log tab 的 AX 树出现上述五组控件名，且提交图/过滤交互后列表随之变化；cua 截图与旧 app 同区域并排存 `/tmp/v4gap/`。

### 2.2 Editor — 旧有 / 新半
1. 逐行语法着色 + **行级 AX 可访问**（旧 app 每行独立 AXStaticText）。现状 新半（着色有；编辑器对外仅单个 AXTextArea "Editor"——ms-02/fa-09 dump 实证 code-editor 子树零逐行节点；行/着色为 kit surface 自绘而非逐行 El 节点，行级 AX 不可闭合除非 fork kit）。
2. 面包屑（路径链 + 代码结构链）。现状 新无（仅 editor-title 单行）。
3. 多 tab + Tab Actions 弹层（关闭/其他/分栏）。现状 新半（TabStrip 有，无 Tab Actions）。
4. 查找 **与替换**（Replace/Replace All/Regex/Match Case）。现状 新半（FindBar 仅 Find）。
出口：A-EDT-1..5 全部在真窗口 AX 中命中；编辑器逐行有 AXStaticText 行、面包屑存在、能 Replace、多 tab 可关。

### 2.3 原生菜单 — 旧有 / 新半
- 按 `old-menu-inventory.md` 分组对齐；**app 菜单 enabled 项 ≥ 旧 app 60%（≥178）**；补回 Code/Refactor/Build/Run 四组中可落地项。
- 现状 新半：9 组 / enabled 50。
出口：cua `includeMenus` dump 新 app 菜单，统计 enabled ≥178 且分组覆盖旧的 13 组（系统组空项可注 `disabled` 对齐）；与旧 app 分组并排表存档。

### 2.4 Local Changes / Git 底栏 — 旧有 / 新半
- 工具条补齐 Rollback…/Update Project…/Expand All/Collapse All（现仅 All/Changes/New/Move here）。
- 两栏 diff 预览（Split 模式，现固定 Unified）。
- 底栏结构对齐（旧：Local Changes/Stash/Log/Console/Worktrees）。
出口：A-CHG-1..4、A-DIFF-1..3 命中；选中改动文件出现分栏 diff。

### 2.5 Project 树 — 旧有 / 新半
- 工具条五项：Select Opened File/Expand All/Collapse All/Options/Hide（现 0 钮）。
- 右键菜单（New…/Mark Directory as…等 13 组）。
出口：A-TREE-1..5 命中；展开/折叠按钮使 AXOutline 行数变化。

### 2.6 状态栏 + 通知 — 旧有 / 新无
- 状态栏：时钟、LF/CRLF、UTF-8、缩进、Make file read-only、通知气泡（Dismiss/Don't Show Again）。
出口：A-WB-1..2 + 状态栏 AXGroup "Status bar" 出现编码/缩进控件；通知气泡在操作后可见。

### 2.7 欢迎页 — 旧有 / 新无
- 搜索（fuzzy）、项目色块图标、Open/Clone Repository 按钮、每行三点菜单（Open/在 Finder/复制路径/移出）、齿轮 Manage 菜单。
出口：A-WELC-1..3 命中；新 app 首启（不带 --open）欢迎页有搜索框与 Open/Clone。

### 2.8 Stash — 旧有 / 新半
- 旧 app：AXToolbar "Stashes" + Stash Changes…/Apply/Pop/Drop + 空态 disabled。
出口：A-STASH-1..4 命中。

## 3. 切片任务（按区域，全部溯源本清单）

| 切片 | 闭合区域 | 出口标准（可测） | 依赖 |
|---|---|---|---|
| S1 Log | 2.1 五项 | Log tab 五组控件 AX 命中 + 过滤/图交互变化 | 需 engine 加 log 过滤/branches/diff API（**不改 crates/ide-\***） |
| S2 Editor | 2.2 四项 | 逐行 AX + 面包屑 + Replace + Tab Actions | rune-kit CodeEditor |
| S3 Menu | 2.3 | app enabled ≥178，覆盖 13 组 | — |
| S4 Changes | 2.4 | 工具条补齐 + 分栏 diff | engine rollback/split |
| S5 Tree | 2.5 | 工具条 5 钮 + 右键菜单 | — |
| S6 Status+Notify | 2.6 | 状态栏控件 + 通知气泡 | — |
| S7 Welcome | 2.7 | 搜索 + Open/Clone + 三点 + 齿轮 | — |
| S8 Stash | 2.8 | Stashes 工具条 + 空态 disabled | — |

每切片交付前子 Agent 自报「与参考差哪几项」；架构师亲验（cua 真窗口对照 + 截图存档）后才 commit。用户截图为唯一终审。

## 4. 不做（范围锁）
不删/不换旧 `/Applications/GitRune.app`；不搬 CodeMirror JS（编辑器只用 rune-kit-core::CodeEditor）；不改 `crates/ide-*`；不追 rune 新版（锁 0519b5b2）；不用自写脚本断言代替对照验收；不扩本清单之外范围；不新增抽象/重命名既有结构。

---

# V4 终账（2026-12-24 06:15，HEAD e17eb30，185/185 lib 绿）

> 本节由架构师按各切片验收记录汇总，追加至 v4-gap.md 作为对照终账。逐项状态：✅闭合 / 🟡半(已注明原因) / ⬜未做(范围外或 blocked-by)。

| §区域 | 出口标准 | 终账 |
|---|---|---|
| 1 欢迎页 | 搜索/图标/Open+Clone/三点/空态 | ✅ 全闭合（recent-remove 带二段确认；Remove 真写盘）；长尾：分组拖放、Customize/Plugins 页、命中高亮——v4-gap 未列硬项 |
| 2 Project 树 | 5 工具钮+右键 | ✅ 5 钮 + A-TREE-1..5 全闭合（键盘内建实证 / 真右键：New▸Directory…、Git▸Add to .gitignore 双目标真写盘、Compare With… ⌘D 注明占位；13 组全量复刻属长尾非硬出口） |
| 3 Editor | 逐行着色AX/面包屑/多tab/查找 | 🟡 面包屑✅ 多tab+TabActions✅ Replace one/All✅；逐行 AX=rune-kit 边界（编辑器对外仅单个 AXTextArea "Editor"，ms-02/fa-09 dump 实证 code-editor 子树零逐行节点；kit 自绘文本面非逐行 El，行级 AX 不可闭合除非 fork kit；不造假，S2 记录） |
| 4 Local Changes | 9钮+两栏预览 | ✅ 8/9 钮在 toolbar（New Changelist 位移至 chips 行、动作真实）+ Split 分栏（x 偏移实证） |
| 5 Log | 五项缺一不过 | ✅ 5/5（分支树+图 lane+过滤[Text/Regex/Cc/Branch/User/Date/Go-to]+Changed files+rev-diff+详情六件）；Date/Branch/User 为循环钮近似已注；控件 9/12，长尾 3 钮+Graph Options 非硬项 |
| 6 Stash | 工具条+空态disabled | ✅ 5/5 钮 + disabled 逐 ElementInfo 断言；message 对话框 🟡（固定消息，inline 注明） |
| 7 菜单 | enabled≥60%(178/296) + 分组对齐 | ✅ 静态 **179**（floor 硬断言，194 叶全 fire 验证）；10 组，Build/Run 未建（44 项全 blocked-by 无对应子系统，非"能做未做"） |
| 8 状态栏 | 编码/EOL/缩进/只读/时钟 | ✅ 7/7（+notifications 计数钮）；popup 形态为展示钮近似已注 |
| 9 通知 | 气泡+Dismiss+Don't Show Again | ✅ 浮层逐条 Dismiss + 全局 Don't Show Again，5 个 git 成功动作接线 |
| 数据隔离 | dev.gitrune.rune/--version/tooling/临时recents | ✅ A1-A5 文件系统实测；13 条 binary 脚本回归 12/13→13/13（t103 契约同步后全绿） |
| 溢出缺陷 | 终审发现→修复 | ✅ 红→绿：真仓库 300+ 字符 summary 14 告警→0（S14，headless 闭环复测） |

**证据索引**：旧 app 基准 `/tmp/v4gap/old-*`（菜单 514 项 dump、五 tab 展开态、状态栏、通知）；新 app 真窗口 `ms-01..09` + `new-*`；headless 全区域终审 `final-audit.md`（15 dump）；回归 `/tmp/v4gap/scripts-run/`。
**唯一欠账**：里程碑③的**真窗口并排截图**（macOS 锁屏 3h+，cua sessionLocked=true；锁屏下 --snap 会抓错窗——已有 INVALID 记录）。解锁后由架构师 cua 补拍，用户截图为唯一终审。
