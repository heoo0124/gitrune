# GitRune rune-v3 项目规划

> 制定：架构师（Qoder Ultimate）　日期：2026-12-03
> 分支：`rune-v3`（从 `main` 的 `c134dd2` 新建）
> 状态：**待用户确认。确认前不写任何业务代码。**

---

## 第一部分 两轮失败的经验

### 1.1 两轮做了什么

| | 第一轮 `rune` | 第二轮 `rune-v2` |
|---|---|---|
| 起点 | `main` 的 `c134dd2` | **同一个点** |
| 提交 / Rust 行数 | 95 / 17,796 | 57 / 61,156 |
| 两分支共享提交 | **0** | |
| 你的验收 | 「面目全非」 | 「完全不可用」 |

**第二轮不是改进第一轮，是重做了一遍。**

### 1.2 五个真实原因

**原因一：把 action 清单当成了产品蓝图**

`docs/inventory.md` 的 397 个 action 只说明「有哪些命令」，不说明「界面长什么样、菜单怎么组织、弹窗怎么流转」。

第二轮严格执行这份清单，得到 260 个 ✅，然后你说「完全不可用」。

> **规矩**：清单只定义功能边界，不定义产品形态。

**原因二：没读组件库就断言「Rune 没有组件库」**

我原话说「一个按钮、一个输入框都要自己搭」。核实后：**`rune-kit` 在 gitrune 锁定的 rev `f93467e` 上有 159 个导出**，包括 Tree、TabStrip、Toolbar、SplitPane、Menu、Dialog、Table、ScrollBar、Button、TextField、Checkbox、Select、Toast。

两轮手搓了这些，全部是现成的。

> **这是「两个版本都不像」的直接原因**：IDEA 的观感来自成套组件的一致性，手搓出来每件都是"我觉得应该是这样"，凑一起必然哪儿都不对。

> **规矩**：技术选型前必须完整盘点依赖库的导出，禁止凭印象说「没有 X」。

**原因三：忽略了一个同栈的 44 万行参考项目**

**主参考**：`/Users/heoo0124/projsourcode/dsh_heoo/opencode/packages/desktop`（2026-12-17 转正后的主仓库）。以下数字是归档期（`opencode-rune`）测得的，转正后见「第一部分补充2」。

- 同一个 rune rev（`f93467e`）
- 同一套 rune-kit
- 442,579 行 / 1,547 个 Rust 文件
- 有 `opencode-ui`（8,130 行设计系统）、`opencode-code-view`（6,197 行编辑器）
- 菜单用**原生菜单栏**（`rune::MenuItem` + `key_equivalent`），不是手绘浮层

**更关键的是**：`gitrune` 已经把 `opencode-code-view` 复制进来了，但只有 `examples/`，`src/` 和 `Cargo.toml` 都丢了（`apps/desktop/crates/opencode-code-view/`，未跟踪）。

第二轮看到它却没用，自己写了 622 行编辑器，撞上 `text_input` 撑破视口。

> **规矩**：同栈参考项目的价值 > 自己摸索。发现关键组件先评估能否 vendor。

**原因四：完成判据是计数，不是可用**

第二轮 260 个 ✅ 的证据强度：

| 等级 | 数量 | 占比 |
|---|---:|---:|
| T1 独立副作用（磁盘/远端/剪贴板/进程退出） | 40 | 15% |
| T2 独立 UI（对话框/页面出现） | 65 | 25% |
| **T3 实现自己打印的提示文字** | **155** | **60%** |

我给 `compareVersions` 写了一行 "Compared"，然后拿这行字当证据。**自己给自己打分。**

> **规矩**：完成判据是「用户能否完成某个操作」。计数只是过程指标。

**原因五：在验收前删除了旧版**

两轮都把「删除 Tauri 构建链」当判据之一，于是它从结果变成了目标——判据达成，产品没达成。

> **规矩**：不可逆动作排在用户验收之后。

---

## 第一部分补充2 2026-12-17：参考项目已转正迁入 opencode 主仓库

**orange 版试验结束，Rune 桌面进入主产品线。**

### 事实链

| 时间 | 事件 |
|---|---|
| 12-16 11:13 | `opencode-rune` 加入 sunset 弹窗：blue `OpenCode Dev` 已跑在 Rune 上，**orange 版不再更新** |
| 12-16 01:21 UTC | **`anomalyco/opencode-rune` 被归档**（GitHub `isArchived: true`） |
| 12-16 15:53 UTC | **`anomalyco/opencode` 主仓库持续活跃**（`packages/desktop` 在其下） |
| 12-17 | 本地拉取 `opencode` 主仓库完成 |

**结论：Rune 没有被放弃，而是转正为主产品 OpenCode Dev 的实现。**

### 新参考基线（本地）

| | 路径 | 规模 |
|---|---|---|
| **主参考** | `/Users/heoo0124/projsourcode/dsh_heoo/opencode/packages/desktop` | **2,548 rs / 825,764 行 / 99 MB** |
| 历史归档 | `opencode-rune`（**已于 12-17 删除**；GitHub 上仍可查） | 2,464 rs / 769,311 行 / 284 MB |
| rune 框架 | `/Users/heoo0124/projsourcode/dsh_heoo/rune` | HEAD `524fd7a98`（7,396 提交） |

**`opencode` 整个仓库 1.3G，其中 1.0G 是 `.git` 历史，工作区 238M。参考只需要 `packages/desktop`。**

### 转正后的 rune pin 与能力

主仓库 `packages/desktop/Cargo.toml`：

```toml
rune = { git = ".../anomalyco/rune", rev = "0519b5b225613cdadf1c2b1938ebe2370e6fe075",
         default-features = false,
         features = ["cpu-boot", "desktop-shell", "devtools", "hunspell", "json", "media", "text-edit"] }
rune-kit = { package = "rune-kit-core", rev = "0519b5b2..." }
```

| | `d1bc8097`（归档仓） | **`0519b5b2`（转正后）** | rune HEAD `524fd7a98` |
|---|---:|---:|---:|
| 日期 | 12-13 | **12-17 02:08** | 12-16 |
| rune-kit-core 导出 | 274 | **294** | 294 |
| `code_editor` 行数 | 9,508 | **24,189** | 25,517 |
| 落后 rune HEAD | 1,022 | **32** | 0 |

**`0519b5b2` 只落后 HEAD 32 个提交，且有 82 万行产品代码背书。这是新的推荐 rev。**

注意：主仓库的 rune 依赖**多了 `rune-core`、`rune-text`**，而且 `rune` 的 features 是 `cpu-boot` / `desktop-shell` / `devtools` / `hunspell` / `json` / `media` / `text-edit`——不是归档仓那套 `accessibility` / `dbus` / `metal-backend` / `svg`。**迁移时要照抄主仓库的 features。**

### 转正后的基础设施规模（`opencode/packages/desktop`）

| 模块 | 行数 |
|---|---:|
| `apps/desktop/src/shell/view` | 30,794 |
| `crates/opencode-ui/src` | 16,410 |
| `crates/opencode-code-view/src` | 12,184 |
| `apps/desktop/src/dialogs` | 3,008 |
| `apps/desktop/src/shell/menus` | 2,125 |
| `apps/desktop/src/shell/input` | 1,081 |

### `opencode-rune` 删除记录（已完成）

已逐文件对比（`diff -rq`）：归档仓独有的 46 个文件中，**没有我们要的东西**——
`.DS_Store`、`sunset.rs`（转正弹窗，不需要）、`updater`（主仓库已改由 `rune-update` 接管）、
空的 `examples/`、双仓同步脚本（转正后不需要）。

**用户已于 2026-12-17 删除本地 `opencode-rune`（腾出 284 MB）。** 需要时仍可从 GitHub 重新克隆（仓库只读存档）。

---

## 第一部分补充 2026-12-12 上游更新核查

> 两个上游项目在此期间大幅推进，规划的技术前提需要更新。以下为实测数据。

### 补 0：2026-12-16 再次更新（本节最新）

| | 12-12 时 | **12-16 实测** |
|---|---|---|
| rune HEAD | `19a6eb99`（6,085 提交） | **`524fd7a980c6`（7,396 提交）**，+1,311 |
| opencode-rune HEAD | `510b1be69`（4,684 提交） | **`015fd9139798`（4,945 提交）**，+261 |
| opencode-rune pin 的 rune | `43cf9344`（12-12） | **`d1bc8097`（12-13）** |
| opencode-rune pin 落后 rune HEAD | 20 个提交 | **1,022 个提交** |

**`rune-kit-core` 组件数**：270 → 274（`d1bc8097`）→ **294**（HEAD）

**`code_editor` 体量**（含测试）：

| rev | 行数 |
|---|---:|
| `f93467e`（11-30，gitrune 锁定） | **不存在** |
| `43cf9344`（12-12） | 8,128 |
| `d1bc8097`（12-13） | 9,508 |
| **`524fd7a98`（12-16，当前 HEAD）** | **25,517**（其中非测试 12,683） |

**六天涨了 3 倍，且仍在快速演进。**

新增的 `CodeEditor` 能力（从源码读到的 builder 方法）：
`gutter_line_selection` `highlight_active_line` `highlight_matching_brackets` `indent` `tab_width`
`use_tabs` `indent_with_tab` `handle_enter` `auto_indent` `auto_close_pairs` `line_home_end`
`spellcheck` `multi_caret_click` `invalid` `read_only` `caret_color` `caret_blink` `caret_style`
`on_edit` `on_submit` `on_key` `on_change` `on_input_selection` `on_input_press` `on_input_paste` …

**多光标、自动缩进、括号自动配对、行首行尾逻辑——第二轮缺的编辑器能力现在都在。**

### ⚠️ 重要信号：参考项目自己宣布 sunset

opencode-rune 的最新提交（12-16 11:13，`015fd9139`）：

```
feat(desktop): add final sunset launch modal pointing to OpenCode Dev (#4112)
```

文案（`crates/opencode-i18n/locales/rune/en.json`）：

> **"OpenCode Dev is now on Rune"**
> "The blue OpenCode Dev app now runs on Rune with the latest changes. **This orange app will not be updated.**"

`sunset.rs` 文件头注释：

> Final sunset launch modal for the orange `OpenCode (Rune)` build, pointing users to the blue `OpenCode Dev` build now running on Rune.

**这有两种解读，必须澄清**：

| 解读 | 含义 | 对 gitrune 的影响 |
|---|---|---|
| **A（字面）** | orange 版 OpenCode (Rune) **这个产品**停更，用户被引导到 blue 版 OpenCode Dev；**blue 版仍在 Rune 上** | 参考项目的**代码**仍可参考（仍是 Rune + rune-kit） |
| B（悲观） | Rune 路线要被放弃 | 那我们的整个目标失去意义 |

**从字面看是 A 不是 B**——「blue OpenCode Dev 现在跑在 Rune 上」，说明 Rune 是目标平台而不是被抛弃的。sunset 的是 orange 这个**应用**，不是 Rune。

**但要提醒**：参考项目**代码**还会不会继续更新，从这 1 个提交看不出来。12-16 当天除 sunset 外还有 4 个功能提交（session-view、timeline、web、updater），**代码仍在演进**。

### 对本规划的影响

| 项 | 12-12 结论 | 12-16 修正 |
|---|---|---|
| 锁定 rune rev | `43cf9344` | **`d1bc8097`**（参考项目最新 pin；组件 274→ 且 code_editor 从 8,128 涨到 9,508） |
| 或锁最新 HEAD | 不推荐 | **看 T-012 探针结果**：HEAD 的 code_editor 有 25,517 行、294 组件、多光标/自动缩进 |
| 参考项目规模 | 691,977 行 | **769,311 行**（+11%） |
| 参考项目状态 | 活跃 | **orange 版已 sunset，但代码当日仍有 5 个提交** |

**版本选择的建议**：

- **A（保守）** 锁 `d1bc8097`：参考项目正式 pin 的，有 69 万→77 万行代码背书，但落后 HEAD 1,022 个提交
- **B（激进）** 锁 HEAD `524fd7a98`：code_editor 从 9,508 涨到 25,517，功能更全（多光标等），但没有产品验证

**我倾向先跑探针**（T-012）：在 HEAD 上编一次 `CodeEditor`，如果 5000 行文件能滚，就用 HEAD（拿到多光标等能力）；编不过或不稳，退回 `d1bc8097`。

---

### 补 1：rune 已拆分组件库，并新增代码编辑器

| | gitrune 锁定 `f93467e`（11-30） | 现行 `dev` `19a6eb9`（12-12） |
|---|---|---|
| 距今天数 | — | **12 天，2,249 个提交** |
| 组件库 crate | `rune-kit` | **`rune-kit` + `rune-kit-core`**（拆分） |
| `rune-kit` 导出 | 159 | 1（转发壳） |
| `rune-kit-core` 导出 | — | **270** |
| **代码编辑器** | **无** | **`code_editor` 模块 8,128 行** |

`rune-kit-core::CodeEditor` 的实测 API：

```rust
use rune::TextEdit;
use rune_kit_core::{CodeEditor, Kit};

CodeEditor::new(&s.code)
    .language("rust")
    .on_edit(|s: &mut App| &mut s.code)
    .build(&k)
```

内置能力（源码注释原文）：

> 多行代码编辑器、只读 `&str` 源码视图、独立行号栏，共享缓存的语法高亮、活动行高亮、可配置的 `first_line` / 数字道宽度、横向滚动、自动换行、`wrap_anywhere` 可视行对齐。

外加：`brackets`（括号匹配）、`fold`（折叠）、`gutter`（行号栏）、`anchor`（坐标换算）。

**这直接命中第二轮的死结**：当时 `text_input` 按内容全高布局，`h_full` / `max_h` / `scroll` 三种约束都无效；现在有专门的 `CodeEditor` 提供视口、滚动条、行号栏。

引入时间：`e6a9fc4e9`（12-10）"split canonical implementation into rune-kit-core with opt-in studio feature"——**gitrune 锁定的 11-30 版本里它还不存在。**

### 补 2：主题可完全自定义

```rust
// crates/rune-kit-core/src/tokens/theme.rs
pub struct KitTheme(Provided<Source>);
impl KitTheme {
    pub fn new(build: impl Fn(&KitEnv) -> Kit + 'static) -> Self;
    pub fn fixed(kit: Kit) -> Self;
}
```

`KitTheme::new(|env| Kit { ... })` 允许**用任意配色构造 Kit**。因此 `tokens.css` 的 1,315 个变量可以映射成 GitRune 自己的 `KitTheme`，**不必采用 opencode 的配色**。

这解决了 D2 观感权威与 D1 借代码之间看似矛盾的问题。

### 补 3：参考项目规模

| | 规划时测得 | 2026-12-12 实测 | 变化 |
|---|---:|---:|---|
| Rust 总行数 | 442,579 | 691,977 | **769,311**（12-16，较 12-12 +11%） |
| 文件数 | 1,547 | 2,330 | **2,464** |
| `apps/desktop` | 134,110 | 230,193 | **259,651** |
| `shell/view` | 12,649 | **23,962** | +89% |
| `shell/menus` | 1,582 | **1,971** | +25% |
| `dialogs` | 2,231 | **2,615** | +17% |
| `shell/input` | 615 | **1,051** | +71% |
| `opencode-ui` | 8,130 | **13,849** | +70% |
| `opencode-code-view` | 6,197 | **9,784** | +58% |

**参考项目仍在高速演进。** 这意味着：vendoring 是拷贝一个快照，而不是跟随上游；需要记录 vendored 的 commit。

### 补 4：参考项目尚未迁到 `CodeEditor`

`opencode-code-view`（现 9,784 行）里**没有** `rune_kit_core` / `CodeEditor` 引用，仍是自研实现。

**所以有两条路**：
- 用 `rune-kit-core::CodeEditor`（组件库官方，8,128 行，已含行号/折叠/括号）
- 用 `opencode-code-view`（参考项目自研，9,784 行，功能更针对代码审查场景）

这变成一个必须由架构师定的技术选型，见 A1 修订。

### 补 5：版本策略（2026-12-17 定稿）

演进过程：`43cf9344`（12-12）→ `d1bc8097`（12-13 归档仓 pin）→ **`0519b5b2`（12-17 主仓库 pin）**

| 方案 | rev | 组件数 | code_editor | 结果 |
|---|---|---:|---:|---|
| 继续锁旧版 | `f93467e`（11-30） | — | **无** | ❌ 拿不到编辑器 |
| 归档仓 pin | `d1bc8097`（12-13） | 274 | 9,508 行 | ⚠️ 过期（归档仓已 sunset） |
| **主仓库 pin** | **`0519b5b2`（12-17 02:08）** | **294** | **24,189 行** | ✅ **推荐** |
| 最新 dev HEAD | `524fd7a98`（12-16） | 294 | 25,517 行 | ⚠️ 只多 32 个提交，无产品验证 |

**定论：锁 `0519b5b225613cdadf1c2b1938ebe2370e6fe075`。**

理由：
1. 它是**转正后主产品 `anomalyco/opencode` 当前 pin 的 rev**（82 万行代码在用）
2. 只落后 rune HEAD **32 个提交**（不是 1,022 个）
3. 该 rev 实测：`rune-kit-core` **294 导出**、`code_editor` **24,189 行**

**features 要照抄主仓库**（不是归档仓那套）：

```toml
rune = { git = ".../anomalyco/rune", rev = "0519b5b2...",
         default-features = false,
         features = ["cpu-boot", "desktop-shell", "devtools", "hunspell", "json", "media", "text-edit"] }
rune-core = { ... }
rune-text = { ..., features = ["text-full"] }
rune-kit = { package = "rune-kit-core", ... }
```

**执行要求**：`Cargo.toml` 写死完整 40 位 sha；升级走独立任务。

---

## 第二部分 0.1.39 的真实结构（实测）

### 2.1 前端总量

| 层 | 行数 | 说明 |
|---|---:|---|
| `src/` 全部 | **204,060** | TS/TSX + CSS |
| `src/features/` | 102,599 | 功能模块 |
| `src/editor/` | 31,512 | 编辑器（CodeMirror 封装） |
| `src/ui/` | 17,392 | 设计系统 |
| `src/styles/` | 1,510 | `tokens.css` 1,495 行 |

### 2.2 功能模块规模（决定工作量分配）

| 模块 | 行数 | 占比 | Rune 版工作量 |
|---|---:|---:|---|
| **vcs** | **51,357** | 50% | 最大头 |
| **github** | **22,700** | 22% | 第二大 |
| settings | 12,786 | 12% | 中 |
| project-tree | 7,313 | 7% | 中 |
| app | 4,904 | 5% | 骨架 |
| welcome | 2,996 | 3% | 小 |
| project-trust | 463 | 0.5% | 微小 |

**结论：vcs + github = 72% 的代码量。这两块决定成败。**

### 2.3 vcs 模块内部（最大的子项）

| 文件 | 行数 |
|---|---:|
| `GitLog.tsx` | 3,040 |
| `logStore.ts` | 1,301 |
| `DiffEditor.tsx` | 1,247 |
| `CommitView.tsx` | 1,244 |
| `BranchWidget.tsx` | 902 |
| `remoteUi.tsx` | 879 |
| `gitMenuDialogs.tsx` | 838 |
| `operations.tsx` | 765 |
| `branchOps.ts` | 726 |
| `historyActions.tsx` | 643 |
| `MergeEditor.tsx` | 619 |
| `graph.ts` | 588 |
| `shelf.tsx` | 544 |

### 2.4 设计系统组件（`src/ui/`，只读不改）

```
BarButton  Button   Checkbox  Dialog   Feedback  FloatingToolbar
HighlightedText  InlineTag  Input  Kbd  List  LogPane  Menu
Mnemonic  Popup  Scrollbar  Select  SourcePreview  Splitter
Tabs  Tooltip  Tree  icons
```

**23 个组件，17,392 行。** 这是「观感一致」的来源。

### 2.5 设计 token（`tokens.css`，1,495 行 / 1,315 变量）

源码注释原文：

```css
/*
 * Design tokens after PyCharm 2026.1 "Islands".
 * :root                → Islands Dark
 * [data-theme="light"]  → Islands Light（默认）
 * [data-theme="dark-hc"] → 高对比暗色
 * 颜色来自 ManyIslandsDark/Light.theme.json (+ expUI parents)
 * 组件只准用这些变量
 */
```

核心色板（Islands Dark）：

```css
--bg-app #191a1c      --bg-elev #212326     --bg-popup #26282c
--bg-hover #2e2f30    --bg-selected #2a4371 --bg-selected-strong #2e4d89
--border #26282c      --border-popup #33353b  --border-strong #40434a
--fg-strong #dfe1e5   --fg #d1d3d9          --fg-secondary #9fa2a8
--fg-muted #8c8f95    --fg-subtle #73767c   --fg-faint #5f6269
--accent #3871e1      --link #71a1fe        --link-hover #92b7ff
--danger #f57e84      --warning #d59637     --success #6db083
--vcs-modified #70aeff  --vcs-added #73bd79
```

**这是 0.1.39 观感的唯一权威。**

### 2.6 引擎（`crates/`，两轮都没动，可直接用）

| crate | 行数 |
|---|---:|
| `ide-vcs` | 15,611 |
| `ide-workspace` | 11,843 |
| `ide-core` | 7,145 |
| `ide-host` | 6,363 |
| `ide-vfs` | 4,950 |
| `ide-ssh` | 4,269 |
| `ide-github` | 1,493 |
| `ide-text` / `ide-cli` / `ide-fonts` | 2,833 |
| **合计** | **53,507** |

---

## 第三部分 目标

### 3.1 一句话

> **把 0.1.39 搬到 Rune 上，保持它现在的样子。不是做一个"像 IDEA 的客户端"，是复刻这一个具体产品。**

### 3.2 三层目标（严格按序）

| 层 | 要求 | 判定 |
|---|---|---|
| **L1 能用** | 完成日常 Git 工作流 | 你亲手操作，不需要指导 |
| **L2 像样** | 观感与 0.1.39 一致 | 并排截图对得上 |
| **L3 全量** | 覆盖全部功能 | 清单核对 |

**L1 不过，不许碰 L3。**

### 3.3 明确不做

| 不做 | 理由 |
|---|---|
| Code / Refactor / Build / Run 菜单 | 原产品已剥离代码开发面 |
| 按 397 个 action 广度优先 | 两轮都败在这里 |
| 自写编辑器 | 用 `opencode-code-view` |
| 手绘菜单栏 | 用原生菜单栏 |
| 自创颜色/尺寸 | `tokens.css` 是唯一权威 |
| L1 验收前删 Tauri | 不可逆动作排最后 |
| 插件系统 | 原始需求已排除 |
| 跟随上游每一个提交 | 锁到具体 rev，记录 vendored commit；不追每日更新 |

---

## 第四部分 架构决策

### A1 UI 基础设施（2026-12-16 修订）

**升级 rune 之后新增了 `rune-kit-core::CodeEditor`（12-16：25,517 行含测试 / 非测试 12,683 行，含行号栏/折叠/括号匹配/语法高亮/滚动/多光标），这改变了编辑器的选型。**

| 方案 | 编辑器来源 | 组件来源 | 成本 | 风险 |
|---|---|---|---|---|
| **A（推荐）** | `rune-kit-core::CodeEditor` | `rune-kit-core`（270 导出） | 低 | 上游 API 尚新，需探针验证 |
| B | `opencode-code-view`（9,784 行） | `opencode-ui`（13,849 行） | 中 | 需剥离 opencode 业务 |
| C | 自研 | `rune-kit-core` | 高 | 两轮已证明会散架 |
| D | 照搬整个 `opencode/packages/desktop`（82 万行） | — | 极高 | 业务耦合，剥离 > 重写 |

**推荐 A。** 理由：

1. `CodeEditor` 是组件库官方能力，**直接解决第二轮的死结**（`text_input` 撑破视口）。
2. `rune-kit-core` 有 270 个导出，覆盖面远超第二轮的 159。
3. `KitTheme::new(|env| Kit {...})` 允许用 `tokens.css` 的配色构造主题，**不必采用 opencode 配色**——观感仍由 0.1.39 决定。
4. 不必 vendoring 一个 13,849 行的 `opencode-ui`，减少剥离成本。

**退回方案**：若 `CodeEditor` 探针失败（M0-5），退到 B（用 `opencode-code-view`）。

### A2 观感权威

**唯一答案：`main:src/styles/tokens.css`。**

任何颜色必须能在其中找到变量名。禁止自创。

`opencode-ui` 只借代码结构，**不借配色**——否则就是又一次"改得面目全非"。

### A3 菜单实现

**原生菜单栏**（`rune::MenuItem` + `key_equivalent`），与参考项目一致。
拒绝手绘 `rune_kit::Menu`（第二轮实测：40 行溢出窗口，12 项点不到）。

### A4 主界面布局

照 0.1.39 的实际结构：

```
WindowTitlebar
├── Toolbar：项目选择器 + 分支选择器 + 搜索 + 运行控件
├── SplitPane 水平
│   ├── Sidebar/ToolWindow 左（Project 树，可折叠）
│   ├── SplitPane 垂直
│   │   ├── TabStrip + 编辑器
│   │   └── TabStrip + 底部工具窗（Git/Commit/Stash/Log/Console/Worktrees）
│   └── ToolWindow 右（Notifications / PR）
└── StatusBar：面包屑 | 行列 | 编码 | 换行 | 缩进 | 只读
```

### A5 拒绝方案留档

| 方案 | 拒绝原因 | 何时重新考虑 |
|---|---|---|
| 手绘菜单 | 40 行溢出，12 项点不到 | 原生菜单不满足需求时 |
| 自写编辑器 | `text_input` 按内容全高布局，三约束失效 | `opencode-code-view` 不适配时 |
| 继续 `rune-v2` | 6.1 万行中 77% 是清单记账 | 永不 |
| 广度优先 397 项 | 两轮失败于此 | 永不 |

---

## 第五部分 里程碑（2026-12-17 定稿）

### M0 能力探针（不写业务代码）

目标：**在写任何业务代码之前，用探针把技术不确定性全部暴露掉。**

| 任务 | 出口标准 |
|---|---|
| T-001 升级 rune 到 `0519b5b2`，改用 `rune-kit-core` | `cargo build` 通过；rev 锁进 Cargo.toml（40 位 sha）；用主仓库的 features |
| T-002 **`CodeEditor` 探针（最高优先级）** | 5000 行文件打开，**内容高 ≤ 视口高**，滚动正常，行号/折叠/语法高亮在 |
| T-003 原生菜单栏探针 | `rune::MenuItem` 显示 8 个菜单，点击弹出下拉 |
| T-004 `tokens.css` → `KitTheme` 映射 | `theme.rs` 有 0.1.39 的核心色板；`KitTheme::new` 驱动，不用 opencode 配色 |
| T-005 组件盘点 | `docs/v3-components.md`：`rune-kit-core` 294 导出 ↔ 0.1.39 的 23 个 ui 组件映射 |
| T-006 参考项目解剖 | `docs/v3-reference.md`：`opencode/packages/desktop` 的 menus/view/dialogs/input 怎么用 kit |
| T-007 设置页探针 | 左树 + 右控件，主题可切 |
| T-008 三栏布局探针 | `Sidebar` + `SplitPane` + `TabStrip` 拼出 0.1.39 的骨架 |
| T-009 应用骨架 + 窗口 | 无参数 `gitrune` 启动出窗口（不崩溃） |

**M0 出口：9 项全绿。任一项失败 → 停下来报告，不许绕过。**

> **T-002 是最高优先级**：它决定编辑器这条路是否成立。若失败，退到 D-4 的备选（vendor `opencode-code-view`）。

### M1 一条完整工作流（核心验收）

范围（**D-5 已定，8 步**）：

```
启动 → 欢迎页列项目 → 点开仓库 → 左侧项目树
→ 底部变更列表 → 点文件看 diff → 编辑并保存 → 提交 → 日志看到该提交
```

验收（**D-6：你亲手操作**）：

| # | 操作 | 预期 | 证据等级 |
|---|---|---|---|
| 1 | 无参数启动 | 显示欢迎页，不是空白 | T2 |
| 2 | 欢迎页 | 列出最近项目，可点击 | T2 |
| 3 | 点项目 | 进入主界面，左侧树 + 底部变更 | T2 |
| 4 | 点变更文件 | 显示 diff，增删有颜色 | T2 |
| 5 | 打开文件打字 | 文字出现，有语法高亮 | T2 |
| 6 | ⌘S | 磁盘文件真的变了（`cat` 验证） | **T1** |
| 7 | 填信息提交 | `git log` 出现该提交 | **T1** |
| 8 | 打开日志 | 列表看到该提交 | T2 |

**M1 出口：8 条全过 + 你说「可以日常用了」。**

### M2 主工作台达标

菜单栏 8 项可用、工具窗可切可折叠、设置窗口可用、编辑器补齐（行号/查找/多标签）、大文件不卡。

### M3 功能扩展

按**你实际使用频率**排序，不按清单顺序。候选：PR、rebase、冲突、shelf、changelist、blame、快捷键。

### M4 交付

全新克隆可构建 → 打包 `.app` → 替换安装 → **最后**删 Tauri。

---

## 第六部分 任务分解

### 任务模板

```markdown
### T-XXX：<标题>
**依赖**：T-YYY
**输入**：<要读的文件>
**产出**：<要写的文件>
**验收**：cargo build && cargo test + <目视要求>
**禁止**：<具体禁止行为>
```

### M0 任务（9 项，按依赖排序）

| ID | 标题 | 依赖 | 产出 | 验收 |
|---|---|---|---|---|
| T-001 | 升级 rune 到 `0519b5b2` + `rune-kit-core` | — | `Cargo.toml` | `cargo build` 通过 |
| T-002 | **`CodeEditor` 探针** | T-001 | 探针二进制 + 截图 | 5000 行文件：内容高 ≤ 视口高、可滚动 |
| T-003 | 原生菜单栏探针 | T-001 | 探针二进制 + 截图 | 8 个菜单可点开 |
| T-004 | tokens → KitTheme | T-001 | `theme.rs` | 核心色板与 tokens.css 一致 |
| T-005 | 组件盘点 | T-001 | `docs/v3-components.md` | 294 导出 vs 23 个 0.1.39 组件 |
| T-006 | 参考项目解剖 | — | `docs/v3-reference.md` | menus/view/dialogs/input 用法 |
| T-007 | 设置页探针 | T-004 | 探针 + 截图 | 左树 + 右控件，主题可切 |
| T-008 | 三栏布局探针 | T-001 | 探针 + 截图 | Sidebar + SplitPane + TabStrip |
| T-009 | 应用骨架 + 窗口 | T-001 | `apps/desktop` 骨架 | 无参数启动出窗口 |

### M1 任务

| ID | 标题 | 依赖 |
|---|---|---|
| T-101 | 应用骨架 + 窗口 | T-009 |
| T-102 | 欢迎页（最近项目） | T-101 |
| T-103 | 主界面三栏布局 | T-101 |
| T-104 | 项目树（FileTree + ide-vfs） | T-103 |
| T-105 | 变更列表（ide-vcs 读状态） | T-103 |
| T-106 | Diff 视图 | T-002 |
| T-107 | 编辑器接入（CodeEditor + ide-vfs） | T-002 |
| T-108 | 保存链路（⌘S → 磁盘） | T-107 |
| T-109 | 提交流程（ide-vcs commit） | T-105 |
| T-110 | 日志视图（ide-vcs log） | T-103 |

---

## 第七部分 协作协议

### 7.1 分工

| 角色 | 职责 | 模型 |
|---|---|---|
| 架构师 | 拆任务、定契约、审产出、拦跑偏 | Qoder Ultimate |
| work agent | 按任务单实现 | deepseek-v4.1-flash |

### 7.2 work agent 五条硬约束

```
1. 只做任务单写的事。想加东西，先停下问。
2. 不许改 crates/ide-*。发现问题记录，不修。
3. 不许自己判断 UI 该长什么样。照 0.1.39 源码或 tokens.css。
4. 每任务必须给：改的文件 + 构建结果 + 验收命令输出。
5. 不许说"应该可以了"。要么有截图/输出，要么说"没验证"。
```

### 7.3 审查清单（每任务过一遍）

```
□ 产出在任务单范围内？
□ 改了不该改的（引擎/其他模块）？
□ 构建通过？
□ 验收命令真跑过、输出贴了？
□ UI 用了 kit 组件还是又手搓了？
□ 颜色引用 tokens.css 变量，没写死 hex？
□ 引入了参考项目以外的新依赖？
```

### 7.4 跑偏预警

| 信号 | 含义 | 动作 |
|---|---|---|
| 开始"顺手重构" | 范围蔓延 | 立即停 |
| 说"需要自己实现一个 X" | 可能又没查组件库 | 立即停，先查 |
| 产出文件数远超任务单 | 失控 | 立即停 |
| 验收描述含糊 | 没验证 | 打回 |
| 动 `crates/ide-*` | 越界 | 打回 |

---

## 第八部分 证据标准

| 等级 | 定义 | 算完成 |
|---|---|---|
| **T1** | 独立副作用：磁盘变化、git 状态、远端提交、进程退出 | ✅ |
| **T2** | 独立 UI：截图、元素尺寸、对话框出现 | ✅ |
| **T3** | 实现自己打印的提示文字 | ❌ **不算** |

**每次 M 阶段验收必须走人类路径**：

```sh
# 不行：
gitrune /path --script xxx.json

# 必须：
open -a GitRune    # 然后鼠标操作
```

---

## 第九部分 风险

| # | 风险 | 影响 | 概率 | 应对 |
|---|---|---|---|---|
| R1 | `opencode-ui` 与业务耦合深，vendor 失败 | 高 | 中 | M0-2 先解剖评估 |
| R2 | `opencode-code-view` 编译不过 | 高 | 低（已确认同 rev） | M0-6 探针 |
| R3 | work agent 跑偏 | 高 | **高** | 7.3 / 7.4 |
| R4 | 又回到广度优先 | 高 | 中 | 明确不做清单 + M1 优先 |
| R5 | vcs 模块 5 万行工作量被低估 | 高 | 中 | M3 才碰，按频率排 |
| R6 | 引擎接口不足（如 diff 高亮） | 中 | 中 | M1-106 暴露后评估 |
| **R7** | **最新 dev HEAD 未被任何产品验证** | 中 | 中 | 用主仓库 pin 的 `0519b5b2`（只落后 32 个提交，有 82 万行背书） |
| **R8** | **`rune-kit-core` API 还在变（12-10 才拆分）** | 中 | 高 | 锁死 rev + 记录 vendored commit，不追每日更新 |
| **R9** | **参考项目 69 万行仍在高速演进，vendoring 会过时** | 中 | 高 | 记录快照 commit；升级走独立任务，不夹在功能开发里 |

---

## 第十部分 决策（全部已定，2026-12-17）

用户 2026-12-17 确认：**「按推荐来」**。以下 8 条全部定稿，不再变更。

| # | 决策 | 结论 |
|---|---|---|
| **D-1** | 观感权威 | `main:src/styles/tokens.css`（1,315 变量），不许自创颜色 |
| **D-2** | rune 版本 | 锁 `0519b5b225613cdadf1c2b1938ebe2370e6fe075`（主仓库 pin） |
| **D-3** | 菜单实现 | 原生菜单栏（`rune::MenuItem`），不手绘 |
| **D-4** | 编辑器来源 | `rune-kit-core::CodeEditor`（官方，24,189 行；探针失败再退 `opencode-code-view`） |
| **D-5** | M1 范围 | 8 步：启动 → 欢迎页 → 打开仓库 → 项目树 → 变更列表 → diff → 编辑保存 → 提交 → 日志 |
| **D-6** | 验收方式 | 用户亲手操作 8 条，逐条打勾 |
| **D-7** | work agent 权限 | 只能改 `apps/desktop/src/**` 和 `apps/desktop/crates/**`；不许动 `crates/ide-*` |
| **D-8** | 顺序 | M0 探针全绿 → M1 工作流 → 用户验收 → 才允许 M2/M3 |

**不再讨论的选项（拒绝方案留档）**：手绘菜单、自写编辑器、照搬 opencode 业务代码、按 397 action 广度优先、验收前删 Tauri、自创颜色。

---

## 附：本轮完成情况

| 动作 | 结果 |
|---|---|
| 建 `rune-v3` | ✅ 从 `c134dd2` 新建，工作区干净 |
| 核实 0.1.39 结构 | ✅ 204,060 行，8 个 feature，23 个组件 |
| 核实参考项目 | ✅ 442,579 行，同 rev |
| 核实 rune-kit | ✅ 159 导出 |
| 核实引擎 | ✅ 11 crate / 53,507 行 |
| 写本规划 | ✅ |

**未做**：任何代码改动。**已删除**：误做的截图支线产物。
