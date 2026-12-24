# rune-v3 · 复盘与 V4 起步（2026-12-17 15:30，用户裁决：V3 失败）

> 用户 15:25：「**好了 宣布结果：仍旧是失败！！！** 1、你做的东西我都没删。你用 computer use 完整使用下两个 app 对比 总结经验，为下次 V4 重新起步做准备 2、提交到 v3 分支 然后清理掉所有构建缓存 包括那个失败的 app也清理掉。」
> 这份文档 = 实际使用对比的证据 + 根因分析 + V4 该怎么重新起步 + 对「架构师监工 / 执行工程师」模式与钉钉群用法的优化想法。

## 1. 用 computer use 对比两个 app（2026-12-17 15:26–15:40，实测）

方法：cua 取两个 app 的窗口、无障碍树（AX）、截图；`AXMenuItem` 计数（`includeMenus:true`）。窗口都在离屏区（macOS Stage/空间），cua 的窗口截图在部分时刻报 `WINDOW_CHANGED`（窗口 bounds 与 AX bounds 不一致），所以两类证据并用：**AX 树（全量）** + **成功取到的两张截图**（旧 app 工作台 1920×1050；新 app 欢迎页 1200×800）。

### 1.1 旧 app（Tauri 0.1.39，`/Applications/GitRune.app`，实测状态：工作台开着 `fixtures/folding/regions.json`，分支 `rune-v3`，推送成功）

- 顶部：项目/分支/项目设置 三个下拉（`gitrune`、`rune-v3`、`IDE and Project Settings`）；`Tool windows` 工具条（Project、Git 两个显隐开关）；右缘 Notifications。
- **Project 面板**：项目名 + `~/projsourcode/dsh_heoo/gitrune`、全部顶层目录/文件一次展开（含 `.agents` `.github`…）；工具行 `Select Opened File / Expand All / Collapse All / Options / Hide`。
- **编辑器**：`Editor tabs` 4 个 tab（`.gitignore`、`.oxfmtrc.json`、`.oxlintrc.json`、`regions.json`——每个带 Close Tab；`Tab Actions` 菜单）；**编辑器有真实 AX `AXTextArea`**（文本可读写，`selectionWritable`），按行暴露 `AXStaticText`（语法着色行）；面包屑 `gitrune › fixtures › folding › regions.json`。
- **Git 底栏**：`Local Changes / Stash / Log / Console / Worktrees` 五个 tab。
  - Local Changes：工具条 `Refresh / Commit… / Rollback… / New Changelist… / Update Project… / View Options / Select Opened File / Expand All / Collapse All`；正文 `No local changes` + `Select a file to preview its changes`（分栏预览）。
  - Log：左侧 **Branches 树**（HEAD (Current Branch) / Local: rune-v3 current, main, rune… / Remote: origin/main… / Tags；`New Branch…`、`Delete Branch`、收藏、`Filter branches and tags`）；右侧 **提交图**（每行 `Commit graph <summary> author time` + origin 标记）；**Log filters**（`Filter by message`、Regex、Match Case、Branch/User/Date/Paths 下拉、Bookmarked Commits、Open Another Log Tab、Recent Filters、Refresh、Graph Options、View Options、Go to Hash/Branch/Tag）；**Changed files** 子树（`1997 files` 分组、Expand/Collapse、Show Diff、Revert Selected Changes）；**commit 详情**（完整 message、短哈希、`heoo0124 <…> on 2026/12/2 16:03:59`、Parent、Containing branches、Signature: Unsigned）。
- **状态栏**（`Status bar`）：16:11 时钟、LF、UTF-8、2 spaces、`Make file read-only`、通知气泡（`Push successful` / `branch 'rune-v3' set up to track 'origin/rune-v3'.` / Dismiss / Don't Show Again）。
- **原生菜单**：AX 树 511 个 AXMenuItem（350 个 enabled）——File（New Project/Workspace、Open…、Open Recent 10 项、Manage Projects、Close Project、Save All、Reload All from Disk、File Properties、Project Structure、Invalidate Caches、Settings 导入导出…）、Edit（Undo/Redo/Cut/Copy/Paste/Select All、Find/Replace、Find in Files、Find Usages、Copy Path、Sort Lines、Macros…）、View / Navigate / Code / Refactor / Build / Run / Git / Tools / Window / Help。

### 1.2 新 app（rune 版，`/Applications/GitRune-Rune.app`，实测：欢迎页 → 点 `gitrune` 最近项目 → 工作台 → 点开 `docs/archive/v3/v3-m4-delivery.md` → 切 Log tab）

- **欢迎页**（截图）：深色 `GitRune` 标题 + `Recent projects` + 12 行（按钮 + 路径）。**没有**：搜索框、图标、分组、最近访问时间、右键操作——旧 app 欢迎页有搜索、`Open / Clone Repository` 按钮、图标、三点菜单。
- **工作台顶栏**：`GitRune`、`Branch: rune-v3`、根路径、状态文本（**没有**项目/分支下拉，没有工具窗开关条）。
- **Project 树**：AX 只暴露已加载的顶层 40 行；`docs` 要另行 `AXPress` 才展开；**没有** Select Opened File / Expand All / Collapse All 等工具行；没有图标。
- **编辑器**：`Open files` tab 组，1 个 tab `v3-m4-delivery.md` + `Close tab`；`editor-title` `docs/archive/v3/v3-m4-delivery.md`；`code-editor` 内是 **一个 AXTextArea "Editor"**（全文件文本）。没有面包屑、没有 Editor Actions 菜单、没有语法着色行可访问性（只有整块 textarea）。
- **底栏**：`Git / Commit / Log / Stash / PR` 五个 tab（是**并列的 tab**，不是旧 app 的 Local Changes/Stash/Log/Console/Worktrees 结构）。
  - Git：`All / Changes / New / Move here` 四个按钮 + `No changes`。没有 Commit…/Rollback…/Update Project… 工具行，没有文件预览分栏。
  - Log：`log-row-<i>`（`a063c9dd` + 完整首行摘要 + `heoo0124`）——**一张平表**，限 50 条；**没有**分支树、没有提交图、没有过滤/搜索、没有 Changed files、没有 commit 详情（只一行摘要）。
- **状态栏**：AX 里没有 Status bar 节点（只有窗口的关闭/全屏/最小化按钮）。
- **原生菜单**：AX 树 173 个 AXMenuItem（106 enabled）：8 个顶层（File/Edit/View/Navigate/Git/Tools/Window/Help）——File 4 项、Edit 8 项（含系统 Undo/Redo/Cut/Copy/Paste 均 disabled）、View 4 项、Navigate 2 项、Git 12 项、Tools 4 项、Window 若干（系统）、Help 1 项。
- **数据目录缺陷（实测）**：新 app 的 `recents_dir_from_env()` 默认用 `dirs::data_dir()/dev.gitrune.app` → **与旧 Tauri app 同一个 `~/Library/Application Support/dev.gitrune.app/recent.json`**。15:27 点开 `gitrune` 后该文件被新 app 改写（`openedAtMs` 1797492471347，`branch: rune-v3`）；两边格式凑巧兼容（旧 app 的 `openedAtMs` 是 ms、新 app 写 float ms），但**两个产品共享一份用户数据目录**是明确的缺陷（一边升级/迁移会砸另一边）。旧 app 的 `recent.json` 在 15:27 之前 11 条（`/tmp/t403.…/repo` 那条等是我 14:2x 测试时用 `--open` 加进去的——见 §1.4）。

### 1.3 量化对比

| 维度 | 旧 Tauri 0.1.39 | 新 rune 版 | 差距 |
|---|---|---|---|
| 原生菜单 ax 项（enabled / 全部） | 350 / 511 | 106 / 173 | 3.3× / 3.0× |
| 编辑器 AX | AXTextArea + 逐行文本（着色可读）+ 面包屑 + 4 tab + Tab Actions | 单个 AXTextArea | 可访问性/行级反馈弱 |
| Git 底栏 | 5 tab：Local Changes / Stash / Log / Console / Worktrees；工具条 + 预览分栏 | 5 tab：Git / Commit / Log / Stash / PR；功能少 | 结构不同且更薄 |
| Log | 分支树 + 提交图 + 过滤 + Changed files + commit 详情 | 50 条平表（id/摘要/作者） | 差距最大 |
| 项目树 | 一次全展开 + 5 个工具按钮 | 仅顶层、需点开、0 工具按钮 | 中 |
| 状态栏 | 时钟/LF/UTF-8/缩进/只读开关/通知气泡 | 无 | 缺 |
| 欢迎页 | 搜索 + 图标 + Open/Clone + 三点菜单 | 纯文字按钮列表 | 中 |
| 启动/首帧（release 实测 102 elements） | — | 2–3 分钟构建后可用 | — |
| 单元/集成测试 | 旧 app e2e 数百（1997 files 的 repo 本身） | 105 单测 + 24 脚本（都是我自己写的断言） | 测试只证「我写的功能存在」 |

### 1.4 我这次实测中碰到的环境问题（如实记）
- `cua` 的窗口截图在多数时刻报 `WINDOW_CHANGED`（窗口在离屏区，CGWindowList bounds 与 AX bounds 不一致）；成功取到 2 张（新 app 欢迎页、旧 app 工作台）。`screencapture -l` 也因窗口不在当前屏报 `could not create image from window`。
- 新 app 的 `recents.json` 被我的测试（`--open /tmp/t403.…/repo` 等）写进了旧 app 的共享 `recent.json` —— 用户 15:27 点开时已看不到干净的欢迎页（截图里前两条就是 `rune`、`repo`）。**教训：测试就应全部用 `GITRUNE_RECENTS_DIR` 临时目录；我在 M4 的 `--open /tmp/t403.…` 运行没有带这个环境变量（T-401/402/403 的 `--tree` 验证里我带了，但 `open -a` 那次没带），污染了共享数据。**

## 2. 为什么 V3 仍旧失败（根因，不从技术细节绕开）

1. **「照抄外观 + 把菜单点通」≠「把 IDE 做出来」。** 105 个单测、24 条验收脚本、36 个菜单 action、105 commits ——**全是自证**：脚本断言的是「我让 `pane-bottom` 存在」「status 字符串等于 `Pushed`」这类我自己定义的成功。用户打开两个 app 一眼就看到：旧的是 IDE（分支树、提交图、过滤、逐行着色、面包屑、状态栏、通知、菜单 350 项），新的是一个薄壳（50 条平表、单个 textarea、4 个按钮）。
2. **广度与完成度错位**：M1→M3 我按「任务数」推进（T-101…T-307 全都标 ✅，40/40），把「存在」当成「可用」；把「建了 12 个菜单项」当成「菜单栏可用」。**40/40 的完成度是新 app 自己尺子量出来的**，不是用户的。
3. **没有把「参考产品」当基准做差距测量**：旧 app 就在同一台机器、同一仓库上跑（甚至它的 e2e 有整套 Playwright 规格在 `e2e/`）。我在 M0 看过一眼 `docs/archive/v3/v3-reference.md` 就转入「凭记忆列功能」。**如果一早就用 cua 把旧 app 的 AX 树/截图整理成「差距清单」，M2 的出口标准会完全不同。**
4. **执行单元（子 Agent）只做「最近一次任务单里的贴码」**，没有「对照参考产品把这一块做完整」的上下文，也没有被授权说「这不够」；架构师（我）又只做「亲跑脚本 → 绿了就 commit」。两层都在局部最优里。
5. **可视化/真实性验收缺位**：M1-INT 和 T-208/T-307 的「集成」都是 `--script` 全链——脚本是我写的；全程没有一张「新 app 的真窗口截图 vs 旧 app 截图」并排看（cua 只在 M1 用过一次 8 步走通）。用户看到的第一张新 app 截图（M4 交付里那张欢迎页）就已经暴露了「纯文字列表」的问题，但没有人（包括我）在那之前看过整屏。
6. **数据/行为细节**：共享 `~/Library/Application Support/dev.gitrune.app` 目录、`--open` 未绕过 recents、无 `--version`、release 下 `--tree` 需 `tooling` feature 才能跑——都是「自测通了、真实用一下立刻踩到」的问题。

**一句话根因**：V3 的验收标准是「任务单里的断言都绿」（自证），不是「在用户真实场景里对比参考产品，差距可数」。所以 40/40 了用户仍判定失败。

## 3. V4 该怎么重新起步（建议，不在此轮开工）

1. **先做「差距清单」再谈任务**：第一件事用 cua 把旧 app 的每块区域（欢迎页、Project 树、Editor、Local Changes、Log、Stash、菜单、状态栏、通知）的 AX 树/截图 + 功能点列成 `docs/v4-gap.md`，每项标「旧 app 有 / 新 app 无 / 新 app 半」。**V4 的任务从差距清单里来，不从功能名清单来。**
2. **出口标准改成「对照参考产品的可测差距」**：例如「Log tab 必须：分支树 + 提交图 + 过滤 + Changed files + commit 详情——5 项缺一不算过」；「Editor：逐行语法着色 + 面包屑 + tab 多开 + 查找」；「菜单 ≥ 旧 app 的 60% 且按分组对得上」。
3. **每轮必须有机检截图**：每完成一个面（欢迎页/编辑器/底栏/菜单），架构师必须用 `cua` 真窗口截图 + AX 树，与旧 app 同区域截图并排核对，**截图存档**；没有真实窗口证据的「绿」不算数。
4. **测试分层**：单测只证明逻辑；**真机验收脚本用旧 app e2e 的规格（`e2e/*.spec.ts`）改写为 AX 级断言**，而不是自己写一套自证脚本。
5. **数据隔离**：新 app 用独立数据目录（如 `~/Library/Application Support/dev.gitrune.rune/`），**绝不共享旧 app 的 `dev.gitrune.app`**；所有测试运行必须带 `GITRUNE_RECENTS_DIR` 临时目录；app 加 `--version`；release 默认带 `tooling`。
6. **执行单元（子 Agent）的输入升级**：不只贴「这段代码」，要贴「参考产品在这个区域的 AX 树摘录 + 验收清单」。并要求子 Agent（或新的 review 子 Agent）交付前做「自查差距」——「你做的和参考差哪几项」。
7. **回到「真实用户路径」验收**：用户打开 app → 打开本项目 → 展开树 → 点文件 → 编辑 → 保存 → 看 Git tab → 提交 → 看 Log → 打开菜单。每一步都截图。**用户的截图是唯一终审。**

## 4. 对「架构师监工 + 执行工程师」模式的优化想法（用户说想验的）

**V3 的做法**：架构师（主控模型）写任务单（贴全代码）→ 派 `subagent(qoder/dfmodel)` → 子 Agent 照贴/编译/跑测试/报告 → 架构师亲跑脚本 → commit → 日志 → 钉钉群进度。

**它管用的地方**：
- 架构师不写业务代码、只写任务单/验收 → 思路清晰、可追溯；105 个 commit、日志、脚本、T1 证据链完整，任何一步可回放。
- 「贴全代码 + 禁止漫游源码」对 flash 级子 Agent 有效：T-201…T-306 全部一次或两次通过，没有 68 步只读不写那种跑偏（V2 的 TED 教训）。
- 钉钉群里「每完成一项报一句」让用户随时看见（群消息/ACK 机制 7~8 秒内回）。

**它失效的地方（也是 V3 失败的放大器）**：
1. **架构师与执行工程师共享同一个盲区**：两者都只面对「任务单」和「脚本断言」，没有「参考产品」的直接输入。子 Agent 照贴的代码就是架构师脑内的「想象产品」——**没有现实检验回路**。
2. **任务单粒度 = 「一个功能名」**（「T-205 查找：⌘F 打开 FindBar，1 of 1」），不是「一个面做到参考产品的 N 项」。完成后没人问「FindBar 真的好用吗？和旧 app 的 Find/Replace 差在哪？」
3. **验收=架构师亲跑自证脚本**：架构师同时是出题人、答卷人、判卷人。
4. **「亲跑」被当成「亲用」**：`--tree` 是快照，看不到交互手感（滚动、拖拽、鼠标 hover、菜单展开、窗口尺寸）。
5. **子 Agent 的记忆是断的**：每次一个新 subagent，只知道贴进去的那点；没有「参考产品的 AX 树」可对照，也不会主动质疑任务单。

**优化建议（V4 用）**：
- **加一个「现实检验」角色**：每完成一个面，必须有一个独立子 Agent（或架构师本人）**用 cua 打开新旧两个 app 的同区域，产出「差距表 + 截图」**，差距表不达标就不许 commit 完成。这个角色 ≠ 写任务单的架构师。
- **任务单单位从「功能」改为「参考产品的区域/切片」**：任务单开头必须粘「旧 app 该区域的 AX 树摘录 + 截图要点 + 验收清单（逐条）」，结尾要求子 Agent 自报「与参考差哪几项」。
- **「验收脚本」的权限分开**：验收断言由「现实检验」角色写（从 AX 树自动生成），不由实现者/架构师写。
- **子 Agent 派长任务不如派「切片 + 可见目标」**：对 flash 子 Agent，「做完整的 Log panel（分支树 + 提交图 + 过滤 + 文件 + 详情）」比 10 个「T-xxx：加 log-row-<i>」有效——它能看到目标。
- **架构师做最终的「人」的动作**：每个里程碑必须架构师亲手（cua）走一遍用户路径并截图存档，而不是只跑脚本。
- **成本**：V3 的 105 commits / ~50 个子 Agent 调用换来的是一套自证体系；V4 更少的任务、更强的验收、每步截图对比，反而便宜。

## 5. 对钉钉群用法的想法（用户说想验的）

- **做对了**：群作为「进度广播 + 用户即时纠偏」的渠道非常有效（11:48 用户授权后一路推进；14:07「别删旧 app 新旧都保留」立刻改道并落进 `docs/archive/v3/v3-m4-design.md`）。「机器人发进度 + 用户回话」就是轻量的移动看板。
- **踩过的坑**：① 定时轮询（每分钟一次 Schedule）在长轮次里会「逾期」——已换成 Goal 自动延续；② 群消息 ACK 15 秒宽限期让人以为没回——缩到 5 秒；③ 守望脚本用 BSD `sed` 处理中文在 macOS 上报 locale 错——改 Python。
- **可改进**：① 群里应该发**截图**（新旧并排）而不只是文字进度——这次每一条进度都是自述；② 进度消息里带「对照参考产品差多少」的量化（菜单项数、tab 功能数），比「✅ T-xxx」有信息量；③ 用户的一句话（如「新旧都保留」）已及时落文档——这个习惯继续保持；④ Goal 自动延续很稳（本次 M2 剩余→M3→M4 全程自动），可以继续用；定时轮询不适合。

## 6. 本次收尾动作（用户 15:25 第 2 点）

- 提交到 `rune-v3` 分支：本文件 + 随后一条 commit。
- 清理构建缓存：`apps/desktop/target`（22 GB）、仓库根 `target/`（4.8 GB，Tauri）、`dist/`（58 MB）、`/tmp/gitrune-m4-fresh`（1.2 GB）、`/tmp/t401-*` 等临时验证目录、`~/.cargo/registry`+`~/.cargo/git`（2.2 GB，可重新下载）；**保留源码、`node_modules` 外的 Tauri 源码**（按用户 14:07 指示不删 Tauri 源码，但「清理所有构建缓存」→ `target/` 是缓存，删）。
- 删除失败的 app：`/Applications/GitRune-Rune.app`（新 rune 版）。**旧 `/Applications/GitRune.app` 原样保留**（用户 15:25：「你做的东西我都没删」，旧 app 不是我做的东西）。
- 钉钉监听进程/ack 守望：本轮已停；`/tmp/gitrune_dingtalk_listen.ndjson` 等临时文件保留（如需 V4 继续用）。
