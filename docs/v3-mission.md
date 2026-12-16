# rune-v3 任务书（完整目标 · 2026-12-17 定稿）

> 这份文档是 rune-v3 项目的**唯一任务定义**。
> 架构师（Qoder Ultimate）制定；work agent（deepseek-v4.1-flash）执行。
> 用户已确认全部决策（「按推荐来」）。**不许再改目标，不许扩大范围。**

---

## 0. 一句话

> **把 GitRune 0.1.39（Tauri + React 前端）的桌面体验搬到 Rune 上，做出一个能替代 0.1.39 日常使用的 Git 客户端——保持它现在的样子。**

不是「做一个像 IDEA 的客户端」，是**复刻这一个具体产品**。

---

## 1. 项目坐标

| 项 | 值 |
|---|---|
| 仓库 | `/Users/heoo0124/projsourcode/dsh_heoo/gitrune` |
| 分支 | **`rune-v3`**（从 `main` 的 `c134dd2` 新建） |
| 起点状态 | `main` 上是 Tauri 版（0.1.39）完整源码；**rune-v3 上没有任何 Rune 代码**，`apps/desktop` 只有两个 `.DS_Store` 和一个空目录 |
| 引擎 | `crates/ide-*`（11 个 crate，53,507 行）**可直接用，不许改** |
| 前端基线 | `main:src/`（204,060 行 TS/TSX+CSS）——只读参照，**不许搬 JS** |
| 观感基线 | `main:src/styles/tokens.css`（1,315 个 CSS 变量）——**唯一颜色/尺寸权威** |
| 已安装 0.1.39 | `/Applications/GitRune.app`（可运行，用于并排对照） |

### 本地参考仓库（不在 gitrune 里）

| 仓库 | 路径 | 版本 | 用途 |
|---|---|---|---|
| **opencode**（主产品，参考） | `/Users/heoo0124/projsourcode/dsh_heoo/opencode` | HEAD `b28cbddde4` | `packages/desktop` = 转正后的 Rune 桌面，**825,764 行** |
| rune（框架） | `/Users/heoo0124/projsourcode/dsh_heoo/rune` | HEAD `524fd7a98` | 源码核对 |

> `opencode-rune`（归档仓）**已删除**。它的继任者是 `opencode/packages/desktop`。

---

## 2. 不可违反的硬约束

### 2.1 技术约束（用户原话 + 核查结论）

| # | 约束 |
|---|---|
| **H1** | **不许搬 CodeMirror 的 JS**。语法高亮用 `rune-highlights`，编辑模型用 `rune-edit` / `rune-kit-core::CodeEditor` |
| **H2** | **不许把「不在清单里」当删除或跳过理由**（第一轮教训：删掉 3 万行编辑器） |
| **H3** | **深度优先**：宁可少做几项但每项真正可用，不做 309 项半成品 |
| **H4** | **做不了就写清原因并报告**，不许自己降级为「不需要」或「不做」 |
| **H5** | **颜色只准从 `tokens.css` 取**，代码里禁止 `#hex` / `rgb()` 字面量 |
| **H6** | **菜单用原生菜单栏**（`rune::MenuItem`），不许手绘 |
| **H7** | **编辑器用 `rune-kit-core::CodeEditor`**，不许自写 |
| **H8** | **不许改 `crates/ide-*`**（引擎）。发现问题记录，不修 |
| **H9** | **验收前不许删 Tauri 版**；删除是最后一步 |
| **H10** | **rune 版本锁死 `0519b5b2`**，不许追每日更新 |

### 2.2 协作约束（给 work agent）

```
1. 只做任务单里写的事。想做额外的，先停下来问架构师。
2. 不许改 crates/ide-*。发现问题记录，不修。
3. 不许自己判断「UI 该长什么样」。照 0.1.39 源码 / tokens.css / 参考项目。
4. 每完成一个任务，必须给：改了哪些文件 + 构建结果 + 验收命令输出。
5. 不许说「应该可以了」。要么有截图/命令输出，要么说「没验证」。
```

**权限边界**：只能改 `apps/desktop/src/**` 和 `apps/desktop/crates/**`。

---

## 3. 目标的三层（严格按序，L1 不过不许碰 L3）

| 层 | 要求 | 判定 |
|---|---|---|
| **L1 能用** | 完成日常 Git 工作流 | **用户亲手操作**，不需要指导 |
| **L2 像样** | 观感与 0.1.39 一致 | 并排截图 / 颜色值对得上 |
| **L3 全量** | 覆盖 397 个 action | 清单核对 |

---

## 4. 已定决策（2026-12-17，全部「按推荐来」）

| # | 决策 | 结论 |
|---|---|---|
| **D-1** | 观感权威 | `main:src/styles/tokens.css`（1,315 变量） |
| **D-2** | rune 版本 | **`0519b5b225613cdadf1c2b1938ebe2370e6fe075`**（主仓库 pin） |
| **D-3** | 菜单 | 原生菜单栏 `rune::MenuItem` + `key_equivalent` |
| **D-4** | 编辑器 | **`rune-kit-core::CodeEditor`**（探针失败才退 `opencode-code-view`） |
| **D-5** | M1 范围 | 8 步（见 §5.2） |
| **D-6** | 验收 | 用户亲手操作 8 条，逐条打勾 |
| **D-7** | work agent 权限 | 只改 `apps/desktop/src/**` + `apps/desktop/crates/**` |
| **D-8** | 顺序 | M0 全绿 → M1 → 用户验收 → 才允许 M2/M3 |

### rune 依赖（照抄主仓库 `opencode/packages/desktop/Cargo.toml`）

```toml
rune = { git = "https://github.com/anomalyco/rune",
         rev = "0519b5b225613cdadf1c2b1938ebe2370e6fe075",
         default-features = false,
         features = ["cpu-boot", "desktop-shell", "devtools", "hunspell", "json", "media", "text-edit"] }
rune-core = { git = "...", rev = "0519b5b2...", default-features = false }
rune-text = { git = "...", rev = "0519b5b2...", default-features = false, features = ["text-full"] }
rune-kit  = { package = "rune-kit-core", git = "...", rev = "0519b5b2..." }
```

> **注意**：features 是 `cpu-boot`/`desktop-shell`/`devtools`/`hunspell`/`json`/`media`/`text-edit`，
> **不是**旧版的 `accessibility`/`dbus`/`metal-backend`/`svg`。写错会编译失败或缺能力。

### 命令基线（`0519b5b2` 上实测）

| 项 | 值 |
|---|---:|
| `rune-kit-core` 导出 | **294** |
| `code_editor` 行数 | **24,189**（含测试） |
| rune HEAD 距离 | 落后 32 个提交 |

---

## 5. 验收标准

### 5.1 M0 探针（9 项，全绿才进 M1）

| ID | 任务 | 出口标准 |
|---|---|---|
| T-001 | 升级 rune 到 `0519b5b2` + `rune-kit-core` | `cargo build` 通过；40 位 sha 写进 Cargo.toml |
| **T-002** | **`CodeEditor` 探针（最高优先级）** | 5000 行文件：**内容高 ≤ 视口高**、可滚动、行号/折叠/语法高亮在 |
| T-003 | 原生菜单栏探针 | 8 个菜单，可点开下拉 |
| T-004 | tokens → `KitTheme` | 核心色板与 tokens.css 一致 |
| T-005 | 组件盘点 | `docs/v3-components.md`：294 导出 ↔ 0.1.39 的 23 个组件 |
| T-006 | 参考项目解剖 | `docs/v3-reference.md` |
| T-007 | 设置页探针 | 左树 + 右控件，主题可切 |
| T-008 | 三栏布局探针 | `Sidebar` + `SplitPane` + `TabStrip` |
| T-009 | 应用骨架 + 窗口 | 无参数启动出窗口 |

**T-002 失败 → 停下来报告**，退到 vendor `opencode-code-view`。

### 5.2 M1 完整工作流（8 步，用户亲手操作）

```
1. 无参数启动          → 显示欢迎页（不是空白）
2. 欢迎页             → 列出最近项目，可点击
3. 点项目             → 进入主界面：左侧树 + 底部变更
4. 点变更文件          → 显示 diff，增删有颜色
5. 打开文件打字         → 文字出现，有语法高亮
6. ⌘S                 → 磁盘文件真的变了（cat 验证）
7. 填信息提交          → git log 出现该提交
8. 打开日志            → 列表看到该提交
```

**M1 出口：8 条全过 + 用户说「可以日常用了」。**

### 5.3 证据分级（强制）

| 等级 | 定义 | 算完成 |
|---|---|---|
| **T1** | 独立副作用：磁盘变化、git 状态、远端提交、进程退出 | ✅ |
| **T2** | 独立 UI：截图、元素尺寸、对话框出现 | ✅ |
| **T3** | **实现自己打印的提示文字** | ❌ **不算** |

**每次 M 阶段验收必须走人类路径**（无参数 `open -a GitRune`，鼠标点），不能只靠 `--script` 注入。

---

## 6. 任务清单

### M0（9 项，按依赖）

| ID | 标题 | 依赖 | 产出 | 验收 |
|---|---|---|---|---|
| T-001 | 升级 rune 到 `0519b5b2` + `rune-kit-core` | — | `Cargo.toml` | `cargo build` |
| T-002 | **`CodeEditor` 探针** | T-001 | 探针 + 截图 | 5000 行：内容高 ≤ 视口高 |
| T-003 | 原生菜单栏探针 | T-001 | 探针 + 截图 | 8 菜单可点 |
| T-004 | tokens → `KitTheme` | T-001 | `theme.rs` | 色板一致 |
| T-005 | 组件盘点 | T-001 | `docs/v3-components.md` | 294 ↔ 23 |
| T-006 | 参考项目解剖 | — | `docs/v3-reference.md` | 用法记录 |
| T-007 | 设置页探针 | T-004 | 探针 + 截图 | 左树右控件 |
| T-008 | 三栏布局探针 | T-001 | 探针 + 截图 | 三栏成形 |
| T-009 | 应用骨架 + 窗口 | T-001 | `apps/desktop` | 无参数启动出窗口 |

### M1（10 项）

| ID | 标题 | 依赖 |
|---|---|---|
| T-101 | 应用骨架 + 窗口 | T-009 |
| T-102 | 欢迎页（最近项目） | T-101 |
| T-103 | 主界面三栏布局 | T-101 |
| T-104 | 项目树（FileTree + ide-vfs） | T-103 |
| T-105 | 变更列表（ide-vcs 状态） | T-103 |
| T-106 | Diff 视图 | T-002 |
| T-107 | 编辑器接入（CodeEditor + ide-vfs） | T-002 |
| T-108 | 保存链路（⌘S → 磁盘） | T-107 |
| T-109 | 提交流程（ide-vcs commit） | T-105 |
| T-110 | 日志视图（ide-vcs log） | T-103 |

### M2 主工作台 / M3 扩展 / M4 交付

- **M2**：菜单栏 8 项可用、工具窗可切、设置窗口可用、编辑器补齐、大文件不卡
- **M3**：按用户实际使用频率排序（PR、rebase、冲突、shelf、changelist、blame…）
- **M4**：全新克隆可构建 → 打包 `.app` → 替换安装 → **最后**删 Tauri

---

## 7. 明确不做

| 不做 | 理由 |
|---|---|
| Code / Refactor / Build / Run 菜单 | 原产品已剥离 |
| 按 397 个 action 广度优先 | 两轮都败在这 |
| 自写编辑器 | 用 `CodeEditor` |
| 手绘菜单栏 | 用原生菜单 |
| 自创颜色/尺寸 | `tokens.css` 唯一权威 |
| L1 验收前删 Tauri | 不可逆动作排最后 |
| 插件系统 | 原始需求已排除 |
| 追 rune 每日更新 | 锁 `0519b5b2` |
| 改 `crates/ide-*` | 引擎只读（发现缺陷记录不修） |

---

## 8. 参考项目速查（`opencode/packages/desktop`）

| 模块 | 行数 | 用途 |
|---|---:|---|
| `apps/desktop/src/shell/view` | 30,794 | 主界面布局（Titlebar/Sidebar/TabStrip/Toolbar） |
| `crates/opencode-ui/src` | 16,410 | 设计系统 |
| `crates/opencode-code-view/src` | 12,184 | 代码视图（备选编辑器） |
| `apps/desktop/src/dialogs` | 3,008 | 设置窗口 |
| `apps/desktop/src/shell/menus` | 2,125 | 原生菜单范式 |
| `apps/desktop/src/shell/input` | 1,081 | 键盘系统 |

**用法**：读它的**用法**（怎么调 kit、怎么摆布局），**不搬业务代码**（opencode 的 session/chat/plugin 全部不要）。

### 0.1.39 观感（`main:src/`）

| 层 | 行数 |
|---|---:|
| `src/features/` | 102,599（vcs 51,357、github 22,700、settings 12,786、project-tree 7,313、app 4,904、welcome 2,996） |
| `src/editor/` | 31,512 |
| `src/ui/` | 17,392（23 个组件） |
| `src/styles/tokens.css` | 1,495 行 / 1,315 变量 |

**核心色板（Islands Dark）**：

```css
--bg-app #191a1c      --bg-elev #212326     --bg-popup #26282c
--bg-hover #2e2f30    --bg-selected #2a4371 --border #26282c
--fg #d1d3d9          --fg-muted #8c8f95    --accent #3871e1
--danger #f57e84      --warning #d59637     --success #6db083
--vcs-modified #70aeff  --vcs-added #73bd79
```

---

## 9. 跑偏预警（出现即停，报告架构师）

| 信号 | 含义 |
|---|---|
| 开始「顺手重构」别的模块 | 范围蔓延 |
| 说「这里需要自己实现一个 X」 | 可能又没查组件库 |
| 产出文件数远超任务单 | 失控 |
| 验收描述含糊（「应该没问题」） | 没验证 |
| 动 `crates/ide-*` | 越界 |
| 用 `#hex` 写颜色 | 违反 H5 |
| 手写菜单/编辑器 | 违反 H6/H7 |

---

## 10. 历史教训（为什么有这些规矩）

| 轮次 | 结果 | 根因 |
|---|---|---|
| 第一轮 `rune` | 「面目全非」 | 把 action 清单当蓝图；自拟清单删错 3 万行编辑器 |
| 第二轮 `rune-v2` | 「完全不可用」 | 60% 证据是自写状态栏文字；没读组件库；忽略参考项目；验收前删 Tauri |

**五条规矩**：
1. 清单只定义功能边界，不定义产品形态
2. 选型前必须盘完依赖库导出（`rune-kit-core` 294 个）
3. 同栈参考项目价值 > 自己摸索（`opencode` 82 万行）
4. 判据是「用户能否完成操作」，不是「✅ 数量」
5. 不可逆动作排最后

---

## 附：相关文件

| 文件 | 内容 |
|---|---|
| `docs/v3-plan.md` | 完整规划（760+ 行），含全部数据出处 |
| `docs/v3-components.md` | T-005 产出（待写） |
| `docs/v3-reference.md` | T-006 产出（待写） |

**本任务书为唯一任务定义。与 `v3-plan.md` 冲突时以本任务书为准。**
