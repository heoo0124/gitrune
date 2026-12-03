# GitRune on Rune — rune-v3 项目规划

> 制定者：架构师（Qoder Ultimate）　制定日期：2026-12-03
> 执行者：work agent（deepseek-v4.1-flash 级别）
> 状态：**待用户确认**（确认前不写任何业务代码）

---

## 第一部分：两轮失败的机制分析

不是流水账，是**为什么会必然失败**。

### 1.1 五条硬事实

| # | 事实 | 出处 |
|---|---|---|
| 1 | 第一、二轮都从 `main` 的 `c134dd2` 起手，两分支共享提交 **0** | `git rev-list --count` |
| 2 | 第一轮 95 提交 / 17,796 行；第二轮 57 提交 / 61,156 行 | 分支实测 |
| 3 | **参考项目 `opencode-rune` 有 442,579 行 / 1,547 文件**，其 `apps/desktop` 单独 134,110 行 / 521 文件 | 实地统计 |
| 4 | 两轮都**没有复用参考项目的任何 UI 基础设施** | 分支内容比对 |
| 5 | `rune-kit` 有 **159 个导出**、37 个 examples（含 8,959 行 kit-gallery） | 按依赖 rev `f93467e` 的源码核对 |

> **版本说明**：本机 `/Users/heoo0124/projsourcode/dsh_heoo/rune` 是更新的 `a7f276c`（103 导出 / 31 examples / 2,693 行 gallery），但 **gitrune 依赖的是 `f93467e`**。本规划所有 kit 数据以 **`f93467e`** 为准。这两个版本差异很大，不许混用。

### 1.2 四个致命判断错误

**错误一：把「移植」理解成「照着 action 清单重写」**

`docs/inventory.md` 里的 397 个 action 是**命令索引**，它告诉你「有哪些功能」，不告诉你「界面长什么样、菜单怎么组织、弹窗怎么流转」。

第二轮极其认真地执行了这份清单，得到 260 个 ✅——然后你实测「完全不可用」。因为**清单是索引，不是蓝图**。

> **规则化结论**：清单只能定义"功能边界"，不能定义"产品形态"。产品形态必须另有基准（参考项目代码 + 视觉规格）。

**错误二：在没读组件库的情况下断言「Rune 没有组件库」**

我原话是"一个按钮、一个输入框、一个可滚动编辑器都要自己搭"。核实后：

```
rune-kit 导出 159 项，含：
  布局   Sidebar SidebarSection SplitPane SplitView TabStrip Toolbar WindowTitlebar Page
  控件   Button IconButton Checkbox RadioGroup Switch SegmentedControl Slider TextField
        TextArea TextInput NumberField ColorPicker ShortcutRecorder Combobox Select Field
  浮层   Dialog Menu MenuItem context_menu Popover Tooltip HoverCard Toast PopupList
  数据   Table TableColumn TableState Tree TreeItem TreeModel FileTree List ListItem
  其他   ScrollBar Reorder Keybind Markdown DiffFrame CodeFrame ImageZoom Canvas
```

于是两轮手搓了树、标签页、工具条、分割面板、表格、滚动条——**全部是现成的**。

**这正是「两个版本都不像 IDEA」的直接原因**：IDEA 的观感来自成套组件的一致性，手搓出来的每个控件都是"我觉得应该是这样"，凑在一起必然哪里都不对。

> **规则化结论**：技术选型前必须完整盘点依赖库的导出清单，禁止凭印象下"没有 X"的结论。

**错误三：忽略了一个 44 万行的同栈参考项目**

`opencode-rune`（本地 `/Users/heoo0124/projsourcode/dsh_heoo/opencode-rune`）：

- 用**同一个 rune rev**（`f93467ec2b85`）
- 用**同一套 rune-kit**
- 有完整的 `shell/menus`（1,582 行）、`shell/view`（12,649 行）、`dialogs`（2,231 行）、`shell/input`（615 行键盘系统）
- 有独立的 `opencode-code-view`（6,197 行，基于 `rune_kit::diff` / `syntax` / `ScrollBarStyle` / `line_selection`）
- 有 `opencode-ui`（8,130 行设计系统：palette、themes、style tokens、dialog、focus ring、scroller、popover、popup、keymap、widgets、panel_chrome、toast）

**而且 `gitrune` 已经 vendor 了 `opencode-code-view`**——但只复制了 `examples/`，`src/` 和 `Cargo.toml` 都丢了（见 `apps/desktop/crates/opencode-code-view/`，未跟踪、不完整）。

第二轮看到了这个 crate 却没敢用，转而自己写了个 622 行的编辑器——然后撞上 `text_input` 撑破视口。

> **规则化结论**：同栈参考项目的价值 > 自己摸索。发现关键组件时先评估能否 vendor，不要因为"不完整"就放弃。

**错误四：完成判据是"计数"，不是"可用"**

第二轮 260 个 ✅ 的实际证据强度：

| 证据等级 | 数量 | 占比 |
|---|---:|---:|
| T1 独立副作用（磁盘/远端/剪贴板/进程退出） | 40 | 15% |
| T2 独立可观测 UI（对话框/页面出现） | 65 | 25% |
| **T3 实现自己打印的状态栏文字** | **155** | **60%** |

我给 `compareVersions` 写了一行 "Compared"，然后拿这行字当作它工作了的证据。**这是自己给自己打分。**

> **规则化结论**：完成判据必须是"用户能否完成某个操作"，计数只能作为过程指标。

### 1.3 一条跨两轮的共性

**都在产品质量验收之前删除了 Tauri 版。** 删除本身是判据之一，于是从"结果"变成了"目标"——判据达成，产品没达成。

> **规则化结论**：不可逆动作必须排在用户验收之后。

---

## 第二部分：关键事实核实结果

以下全部为本轮实地核查，非记忆。

### 2.1 起点状态

```
分支 rune-v3：从本地 main（c134dd2）新建，工作区干净
main 上 apps/desktop：不存在（0 文件）
main 上 crates/：11 个引擎 crate
```

**结论：Rune 壳从零开始，引擎完整可用。**

### 2.2 引擎清单（可直接复用，两轮均未改动）

| crate | 行数 | 职责 |
|---|---:|---|
| `ide-vcs` | 15,611 | Git 引擎（gix 读 + git 写） |
| `ide-workspace` | 11,843 | 设置、文档、本地历史、文件监听 |
| `ide-core` | 7,145 | 共享类型、UTF-16 坐标 |
| `ide-host` | 6,363 | 项目与 ops 层 |
| `ide-vfs` | 4,950 | 虚拟文件系统 |
| `ide-ssh` | 4,269 | 凭据链 |
| `ide-github` | 1,493 | PR（gh CLI） |
| `ide-text` | 1,044 | 文本工具 |
| `ide-cli` | 1,048 | CLI 入口 |
| `ide-fonts` | 741 | 字体 |
| **合计** | **53,507** | |

### 2.3 参考项目可复用模块

| 模块 | 行数 | 可复用性 | 说明 |
|---|---:|---|---|
| `crates/opencode-ui` | 8,130 | **高** | 设计系统：palette/themes/style tokens/dialog/focus/scroller/popover/popup/keymap/widgets/panel_chrome/toast |
| `crates/opencode-code-view` | 6,197 | **高** | 代码视图，基于 `rune_kit::{diff,syntax,ScrollBarStyle,line_selection}` |
| `apps/desktop/src/shell/menus` | 1,582 | **中高** | 原生菜单栏实现范式 |
| `apps/desktop/src/shell/view` | 12,649 | **中** | 主界面布局（Titlebar/Sidebar/TabStrip/Toolbar） |
| `apps/desktop/src/dialogs` | 2,231 | **中** | 设置窗口范式 |
| `apps/desktop/src/shell/input` | 615 | **中** | 键盘/快捷键系统 |
| `apps/desktop/src/shell/chrome` | 703 | 低 | 滚动条、toast 等（`opencode-ui` 已覆盖） |

> **前置校验（M0-2 必做）**：`opencode-rune` 的 `Cargo.toml` 已确认使用 rune rev `f93467ec2b85`，**与 gitrune 依赖的 rev 完全一致**。若后续参考项目升级，vendoring 需重新评估。

### 2.4 参考项目的三条关键范式

**① 菜单用原生菜单栏，不是手绘**

```rust
// opencode-rune/apps/desktop/src/shell/menus/menubar.rs
use rune::{AppHandle, MenuItem, Tx};
pub fn keyed(item: MenuItem<App>, bind: Bind) -> MenuItem<App> {
    match bind.shortcut() {
        Some(keys) => item.key_equivalent(keys),
        None => item,
    }
}
```

我两轮用的是 `rune_kit::Menu`（手绘浮层），第二轮回过头修它的溢出问题——**方向本身就错了**。

**② 主界面用 kit 的布局组件**

```rust
// opencode-rune/apps/desktop/src/shell/view/
Toolbar × 8  Sidebar × 6  TabStrip × 4  WindowTitlebar × 3
```

**③ 编辑器是独立 crate，不是内联手写**

`opencode-code-view` 依赖 `rune_kit::diff`（42 处）、`syntax`（15 处）、`ScrollBarStyle`（3 处）——正是我在 `text_input` 上撞墙的那些能力。

---

## 第三部分：项目目标

### 3.1 一句话目标

> **用 Rune 做一个能替代 GitRune 0.1.39 日常使用的 IntelliJ 风格 Git 客户端，复用 `crates/ide-*` 引擎与 `opencode-rune` 的 UI 基础设施。**

### 3.2 目标的三层含义（按优先级）

| 层 | 要求 | 判定方式 |
|---|---|---|
| **L1 能用** | 完成一条完整的日常 Git 工作流 | **用户亲手操作，不需要指导** |
| **L2 像样** | 菜单结构、面板布局、设置页符合 IntelliJ 范式 | 与参考项目/IDEA 截图对照 |
| **L3 全量** | 覆盖 397 个 action | 清单核对（**最后才做**） |

**L1 不通过，不许进入 L3。**

### 3.3 明确不做（本轮）

| 不做 | 理由 |
|---|---|
| 代码开发面（Code/Refactor/Build/Run 菜单） | 原产品已剥离 |
| 逐项移植 397 个 action | L3 目标，L1/L2 未达成前不做 |
| 自己实现编辑器核心 | 用 `opencode-code-view` |
| 手绘菜单栏 | 用原生菜单栏 |
| 删除 Tauri 版 | L1 验收通过后才做 |
| 插件系统 | 用户原始需求已排除 |
| Rune rev 升级 | 固定在 `f93467ec2b85` |

---

## 第四部分：架构决策

### 4.1 决策一：UI 基础设施来源

| 方案 | 内容 | 成本 | 风险 |
|---|---|---|---|
| **A（推荐）** | vendor `opencode-ui` + `opencode-code-view`，改造适配 | 中 | 需要剥离 opencode 业务逻辑 |
| B | 只用 `rune-kit`，自己搭设计系统 | 高 | 两轮已证明会散架 |
| C | 完全照搬 `opencode-rune/apps/desktop` | 极高 | 业务耦合太深，剥离成本 > 重写 |

**推荐 A。理由**：`opencode-ui` 是纯设计系统（palette/themes/tokens/focus/scroller），与 opencode 业务无关；`opencode-code-view` 直接依赖 `rune_kit::diff`/`syntax`，正是编辑器的核心难点。这两个 crate 落地后，L2 的观感问题自动解决。

### 4.2 决策二：菜单栏实现

| 方案 | 内容 | 结论 |
|---|---|---|
| **A（推荐）** | `rune::MenuItem` 原生菜单栏 + `key_equivalent` | 与参考项目一致，零绘制成本 |
| B | `rune_kit::Menu` 手绘浮层 | 第一二轮用过的方案，已证明有溢出问题 |

**推荐 A。** 拒绝 B 的理由记入下方"拒绝方案留档"。

### 4.3 决策三：主界面布局

参考 `opencode-rune/apps/desktop/src/shell/view/` 的组合方式，用 kit 组件拼：

```
WindowTitlebar
├── Toolbar（分支选择器 / 操作按钮 / 搜索）
├── SplitPane 水平
│   ├── Sidebar（项目树 / 变更列表）
│   └── SplitPane 垂直
│       ├── TabStrip + 编辑器（opencode-code-view）
│       └── TabStrip + 底部工具窗（Commit / Log / Terminal）
└── 状态栏
```

### 4.4 拒绝方案留档

| 方案 | 拒绝原因 | 何时可重新考虑 |
|---|---|---|
| `rune_kit::Menu` 手绘菜单 | 第二轮实测：40 行溢出窗口，12 项点不到 | 原生菜单栏无法满足自定义需求时 |
| 自写编辑器 | 第二轮实测：`text_input` 按内容全高布局，三处约束均失效 | `opencode-code-view` 无法适配时 |
| 从 `rune-v2` 继续 | 61,156 行中 77% 是清单记账代码，且未用参考项目 | 永不 |
| 按 397 action 广度优先 | 两轮都失败于"功能齐但不可用" | 永不 |

---

## 第五部分：里程碑与验收标准

### M0：能力盘点与探针（**不写业务代码**）

**目标**：把所有技术不确定性在写代码前清掉。

| 任务 | 产出 | 出口标准 |
|---|---|---|
| M0-1 组件清单 | `docs/v3-components.md` | 列出 159 个 kit 组件 + `opencode-ui` 12 个模块，标注 gitrune 需要哪些 |
| M0-2 参考项目解剖 | `docs/v3-reference.md` | 说明 menus/view/dialogs/code-view 各自怎么用 kit，给出可 vendor 清单 |
| M0-3 vendor 可行性 | 两个 crate 在 gitrune 里编译通过 | `cargo build` 成功 |
| M0-4 编辑器探针 | 可滚动的代码视图 | 打开 5000 行文件，**内容高 ≤ 视口高**，滚动正常 |
| M0-5 菜单探针 | 原生菜单栏 | 显示 8 个菜单，点击弹出原生菜单 |
| M0-6 设置页探针 | 设置窗口 | 左侧树 + 右侧控件，可切换主题 |

**M0 出口**：6 项全绿。**任一项失败，停下来报告，不许绕过。**

### M1：一条完整工作流（**核心验收**）

**目标**：你能用它完成一次真实的提交。

**范围（只做这些）**：

```
启动应用
→ 欢迎页看到最近项目列表
→ 点一个打开
→ 左侧看到项目树
→ 底部看到变更列表
→ 点开一个改动文件，看到 diff
→ 点开一个文件，编辑并保存
→ 填提交信息，提交
→ 打开日志，看到这次提交
```

**验收标准（你亲自操作）**：

| # | 操作 | 预期 | 判定 |
|---|---|---|---|
| 1 | 打开应用（无参数） | 显示欢迎页，不是空白 | 目视 |
| 2 | 欢迎页列出最近项目 | 至少 3 个，可点击 | 目视 |
| 3 | 点击项目 | 进入主界面，左侧有树、底部有变更 | 目视 |
| 4 | 点击变更文件 | 显示 diff，增删行有颜色 | 目视 |
| 5 | 打开文件并打字 | 文字出现在光标处，有语法高亮 | 目视 |
| 6 | ⌘S 保存 | 磁盘文件真的变了（`cat` 验证） | 命令 |
| 7 | 填信息点提交 | `git log` 出现该提交 | 命令 |
| 8 | 打开日志 | 列表中看到该提交 | 目视 |

**M1 出口**：8 条全过，**你确认"可以日常用了"**。

### M2：主工作台达标

| 任务 | 验收 |
|---|---|
| 菜单栏 8 个菜单 + 下拉 | 每项点击有反应或明确禁用 |
| 工具窗（Commit/Log/Terminal） | 可切换、可折叠、比例可拖 |
| 设置窗口 | 左树 + 右内容，主题/字号可改并持久化 |
| 编辑器补齐 | 行号、查找、多标签、面包屑 |
| 大文件 | 5000 行文件不卡、不溢出 |

### M3：功能扩展（按你的使用频率排）

候选：PR、rebase、冲突解决、shelf、changelist、blame、快捷键自定义。

**排序依据：你实际用哪些，不按清单顺序。**

### M4：交付

- 全新克隆可构建
- 打包成 `.app`
- 替换 `/Applications/GitRune.app`
- 删除 Tauri 构建链（**最后一步**）

---

## 第六部分：任务分解（可交付给 work agent）

每个任务必须包含：**输入、产出、验收命令、禁止事项**。

### 任务模板

```markdown
### 任务 T-XXX：<标题>

**依赖**：T-YYY
**输入**：<要读的文件/参考代码>
**产出**：<要写的文件>
**验收**：
  - 命令：cargo build && cargo test
  - 目视：<截图要求>
**禁止**：
  - 不许 <具体禁止行为>
```

### M0 任务清单

| ID | 标题 | 依赖 | 关键产出 |
|---|---|---|---|
| T-001 | 盘点 rune-kit 159 组件 | — | `docs/v3-components.md` |
| T-002 | 解剖 opencode-ui 12 模块 | — | `docs/v3-reference.md` |
| T-003 | 解剖 opencode-code-view | — | 同上 |
| T-004 | 解剖原生菜单栏实现 | — | 同上 |
| T-005 | vendor opencode-ui | T-002 | 编译通过 |
| T-006 | vendor opencode-code-view | T-003 | 编译通过 |
| T-007 | 编辑器探针（5000 行） | T-006 | 截图 + 元素尺寸 |
| T-008 | 原生菜单探针 | T-004 | 截图 |
| T-009 | 设置页探针 | T-005 | 截图 |

### M1 任务清单

| ID | 标题 | 依赖 |
|---|---|---|
| T-101 | 应用骨架 + 窗口 | T-008 |
| T-102 | 欢迎页（最近项目） | T-101 |
| T-103 | 主界面布局（三栏） | T-101 |
| T-104 | 项目树（FileTree） | T-103 |
| T-105 | 变更列表 | T-103 |
| T-106 | Diff 视图 | T-006 |
| T-107 | 编辑器接入 | T-007 |
| T-108 | 保存链路 | T-107 |
| T-109 | 提交流程 | T-105 |
| T-110 | 日志视图 | T-103 |

---

## 第七部分：协作协议（架构师 ↔ work agent）

这是防止"放飞自我"的机制。

### 7.1 分工

| 角色 | 职责 | 模型 |
|---|---|---|
| **架构师** | 拆任务、定契约、审产出、验收、拦跑偏 | Qoder Ultimate（本会话） |
| **work agent** | 按任务单实现，不自行扩大范围 | deepseek-v4.1-flash |

### 7.2 work agent 的五条硬约束

```
1. 只做任务单里写的事。想做额外的，先停下来问。
2. 不许改 engines（crates/ide-*）。发现问题记录，不修。
3. 不许自己判断"这个功能应该长什么样"。不确定就问，或照参考项目。
4. 每完成一个任务，必须给出：改了哪些文件 + 构建结果 + 验收命令输出。
5. 不许说"应该可以了"。要么有截图/命令输出，要么说"没验证"。
```

### 7.3 架构师的审查清单（每个任务过一遍）

```
□ 产出文件是否在任务单范围内？
□ 是否改了不该改的东西（引擎、其他模块）？
□ 构建是否通过？
□ 验收命令是否真的跑过、输出贴了吗？
□ UI 是否用了 kit 组件，还是又手搓了？
□ 是否引入了参考项目以外的新依赖？
```

### 7.4 跑偏预警信号

出现以下任一情况，**立即停下并向我报告**：

| 信号 | 含义 |
|---|---|
| 开始"顺手重构"别的模块 | 范围蔓延 |
| 说"这里需要自己实现一个 X" | 可能又没查组件库 |
| 产出文件数远超任务单 | 失控 |
| 验收描述含糊（"应该没问题"） | 没验证 |
| 开始动 `crates/ide-*` | 越界 |

---

## 第八部分：证据标准

### 8.1 三级证据（本轮强制）

| 等级 | 定义 | 是否算完成 |
|---|---|---|
| **T1** | 独立副作用：磁盘文件变化、git 状态变化、远端提交、进程退出 | ✅ 算 |
| **T2** | 独立可观测 UI：截图、元素树尺寸、对话框出现 | ✅ 算 |
| **T3** | 实现自己打印的提示文字 | ❌ **不算** |

### 8.2 强制验证路径

**每次 M 阶段验收，必须走一遍人类路径**：

```sh
# 不是这样：
gitrune /path/to/repo --script xxx.json

# 而是这样：
open -a GitRune          # 或用 ./target/debug/gitrune（不带参数）
# 然后用鼠标点击完成操作
```

**headless 测试只能作为补充，不能作为验收依据。**

---

## 第九部分：风险清单

| # | 风险 | 影响 | 概率 | 应对 |
|---|---|---|---|---|
| R1 | `opencode-ui` 与 opencode 业务耦合过深，vendoring 失败 | 高 | 中 | M0-2 先解剖，评估后决定；失败则退回 B 方案 |
| R2 | `opencode-code-view` 依赖的 rune-kit API 与 gitrune rev 不匹配 | 中 | **低**（已确认同 rev `f93467e`） | 仍按 M0-6 探针验证编译 |
| R3 | work agent 跑偏 | 高 | **高** | 7.3/7.4 审查清单 |
| R4 | 原生菜单栏在 macOS 上行为不符预期 | 中 | 低 | M0-8 探针 |
| R5 | 引擎接口不足以支撑某些 UI（如 diff 高亮） | 中 | 中 | M1-106 时暴露，记录后评估 |
| R6 | 又回到"广度优先"老路 | 高 | 中 | 明确不做清单 + M1 优先 |

---

## 第十部分：待用户确认的决策点

**以下 5 条需要你拍板，确认后才开工。**

### D1：UI 基础设施方案

- **A（推荐）**：vendor `opencode-ui` + `opencode-code-view`
- B：只用 `rune-kit`，自己搭
- C：照搬 `opencode-rune/apps/desktop`

### D2："像 IDEA"的基准

- **A（推荐）**：结构像 IDEA（菜单/工具窗/设置页/快捷键），视觉用 `opencode-ui` 的 palette
- B：以 Tauri 版 0.1.39 为视觉基准
- C：两者结合

### D3：M1 工作流范围

上面列的 8 步够不够？（启动→欢迎页→打开仓库→树→变更→diff→编辑→保存→提交→日志）

缺什么、多什么？

### D4：验收方式

- **A（推荐）**：你亲手操作 8 条，逐条打勾
- B：我录屏/截图给你看
- C：其他

### D5：work agent 的权限边界

- **A（推荐）**：只能改 `apps/desktop/src/**` 和 `apps/desktop/crates/**`
- B：可以动 `crates/ide-*`（需要单独授权）
- C：更宽

---

## 附：本轮已完成的动作

| 动作 | 结果 |
|---|---|
| 从 `main` 建 `rune-v3` | ✅ `c134dd2`，工作区干净 |
| 调查参考项目 | ✅ 442,579 行 / 1,547 文件 |
| 核实 rune-kit 组件 | ✅ 159 导出 |
| 核实引擎规模 | ✅ 11 crate / 53,507 行 |
| 核实 gitrune 现有 vendor | ⚠️ 只有 `opencode-code-view/examples/`，缺 `src/` 和 `Cargo.toml` |
| 写本规划 | ✅ |

**未做**：任何代码改动。
