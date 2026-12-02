# Rune 编辑器重建

删 Tauri 版时，我按自己写的「功能清单」把整个 IDE 壳判成了范围外，删掉了编辑器。这份文档记录重建过程。

**判据**：每一步都要有端到端证据（真实文件 + 截图 / 元素树测量），不许「上游有所以算过」。

---

## 第一步：虚拟化代码视图（只读）✅

### 做了什么

| 文件 | 内容 |
|---|---|
| `apps/desktop/src/editor.rs` | 读文件、按扩展名选词法器、按行切分高亮 run |
| `apps/desktop/src/views/editor.rs` | 虚拟化渲染：只建可见行的元素 |
| `apps/desktop/src/theme.rs` | 加 `syntax` 颜色表，值取自 `tokens.css` 的 `--syn-*` |

### 关键发现：`rune_highlights` 的 range 含尾随空格

实测输出：

```
0..3  keyword.declaration  "fn "     ← 不是 "fn"
3..7  function.definition  "main"
7..12 punctuation.bracket  "() {}"
```

**直接按 range 上色会把空格也染色。** 所以每个 run 在绘制前先 `trim_end()`，并有一条测试
（`a_run_is_trimmed_of_its_trailing_space`）钉住这件事。

### 虚拟化实测

5002 行真实 Rust 文件（`/tmp/ed-test/big.rs`）：

```
绘制的行数: 35  (文件 5002 行)
前几行: ['editor-line-1', 'editor-line-2', 'editor-line-3']
```

**35 / 5002 = 0.7%** —— 只建一个屏幕的量。滚动到中部行数不变（单元测试
`a_large_file_draws_a_screenful` 断言顶部与中部行数相等）。

### 语法着色实测（像素采样）

从渲染图的有色像素统计：

| 采样颜色 | 匹配 token | tokens.css 对照 |
|---|---|---|
| `(0, 51, 179)` = `#0033b3` | `keyword` | ✅ `--syn-keyword`（Light）|
| `(23, 80, 235)` = `#1750EB` | `number` | ✅ `--syn-number`（Light）|
| `(0, 98, 122)` = `#00627A` | `function` | ✅ `--syn-function`（Light）|

三种 token 三种颜色，**全部与 IDEA 原始配色精确一致**。

### 门禁

- `cargo build` 零警告
- `cargo clippy` 零警告
- `cargo test --bin gitrune` **233 个全绿**（editor 模块 13 个）

### 留下的缺口

| 缺口 | 说明 |
|---|---|
| 不能编辑 | 这是只读视图，第二步做 |
| 无横向滚动 | 长行被裁剪 |
| 大文件保护 | >8MB 拒绝打开（`read` 里） |

**后被第二步取代**：这里的虚拟化渲染（`visible_rows` + 手绘行元素）在第二步被
`rune::text_input` 取代——实测它对 5002 行文件只渲染 56 个字形，本身就是虚拟化的。
`visible_rows` 因此成了死代码，已删除，不留「看起来还在用」的东西。

---

## 第二步：可编辑 ✅

### 做了什么

`Document` 现在持有 `rune_edit::TextEdit` 模型（文本 + 光标 + 选区 + 撤销历史），视图用
`rune::text_input` 渲染它——**编辑、光标、选区、撤销全部由 rune-edit 负责**，外壳只做三件事：

1. 打开时把语法色作为 `Mark::Color` 标记塞进模型
2. `⌘S` 把 `model.text` 写回磁盘
3. `⌘Z` / `⇧⌘Z` 调 `model.undo()` / `model.redo()`

### 为什么能同时有编辑和语法高亮

`Mark::Color(String)` 存 `#rrggbb`。`rune-edit` 的 history **记录每次改动两侧的 marks**，
所以敲字时颜色跟着保留。这是查 `model.rs` 才发现的——否则只能要么放弃高亮，要么放弃编辑。

### 为什么不用自己的虚拟化视图

第一步我写了 35/5002 行的虚拟化渲染，但那是**只读**的。第二步必须用 `text_input`，因为
自建编辑循环意味着重写光标、选区、IME、撤销——`rune-edit` 已经有。

实测 `text_input` 对 5002 行文件**只渲染 56 个字形**（`layout nodes 2`），首帧 57-98ms。
它自己就是虚拟化的。

### 端到端验收（真实仓库 `/tmp/save-test`）

**验收 1：改一行 → 保存 → git diff 确认**

```
原始: line one|line two|line three|
操作: 打开 a.txt → ⌘A → 输入 EDITED → ⌘S
磁盘: EDITED
git diff: 1 file changed, 1 insertion(+), 3 deletions(-)
```

**验收 2：撤销 → 内容回退**

```
操作: 打开 → ⌘A → 输入 TEMPORARY → ⌘S → ⌘Z → ⌘S
最终: line one / line two / line three   ← 完全回退
git diff: 空
```

### 语法着色在编辑模式生效（像素采样）

| 采样颜色 | token | tokens.css 对照 |
|---|---|---|
| `(0, 51, 179)` | `#0033b3` keyword | ✅ `--syn-keyword` |
| `(23, 80, 235)` | `#1750EB` number | ✅ `--syn-number` |
| `(0, 98, 122)` | `#00627A` function | ✅ `--syn-function` |

### 途中抓到的真 bug：线性空间 vs sRGB

第一版 `hex_of` 直接 `channel * 255`，结果：
- `fn` 的 keyword 变成 `#000873`（应该是 `#0033b3`）——**明显偏暗**

根因：`rune::Color` 存的是**线性空间**，`Color::hex()` 才做 sRGB 转换。改用 `Color::hex()`
后全部对上。测试也从「断言一个字面值」改成「每个主题色 hex 往返一致」——后者能抓这类错，
前者不能。

### 门禁

`cargo build` 零警告，`cargo clippy` 零警告，**236 个测试全绿**。

### 留下的缺口

| 缺口 | 说明 |
|---|---|
| 无实时重新高亮 | 在字符串里打字不会立刻变色，要重开文件才刷新。需要 debounce + 重算 marks |
| 无标签页 | 一次只开一个文件，第三步 |
| 无横向滚动 | 长行被裁剪 |
| 无行号栏 | `text_input` 不自带行号，需要另做 |
| 滚动位置不持久 | 重开后回到顶部 |

## 第三步：标签页 ✅

### 做了什么

新增 `apps/desktop/src/tabs.rs`：`Tabs { open: Vec<Document>, active: usize }`。
`App.editor: Option<Document>` 改为 `App.tabs: Tabs`。

视图上方是标签栏，每个标签显示文件名（不是路径——三个路径放不下，也不比文件名更能区分）、
未保存标记 `•`、关闭按钮 `×`。

### 一个关键细节：文本框的 key 必须带标签序号

`rune` 按 key 保存元素状态，而文本框的状态就是它构造时拿到的 model。**跨文档复用同一个 key
会让第二个标签显示第一个的文本**。所以 key 是 `editor-field-{active}`，每个文档一个文本框。

### 端到端验收（真实仓库 `/tmp/tab-test`，三文件 AAA/BBB/CCC）

**验收：同时开 3 个文件，切换后各自内容正确**

| 操作 | 元素树里的文本框内容 |
|---|---|
| 打开 alpha → beta → gamma | `'CCC third\n'`（最后打开的在前）|
| 点 `editor-tab-0` | `'AAA first\n'` |
| 点 `editor-tab-1` | `'BBB second\n'` |
| 点 `editor-tab-2` | `'CCC third\n'` |

标签顺序也从元素树确认：`editor-tab-0` x=265.5（alpha）、`editor-tab-1` x=350.4（beta）、
`editor-tab-2` x=429.8（gamma）——左到右是打开顺序。

**未保存标记**：在 beta 里打字 → 标签文字变为 `beta.txt •`。

**关闭**：3 个标签点 `editor-tab-close-1` → 剩 2 个，前面的是 gamma。

**重复打开**：连点同一文件三次 → 只有 1 个标签。同一文件两份副本会让两次编辑分叉，只有一次
保存能赢，所以按路径去重。

### 门禁

`cargo build` 零警告，`cargo clippy` 零警告，**241 个测试全绿**（tabs 模块 6 个）。

### 留下的缺口

| 缺口 | 说明 |
|---|---|
| 关闭不确认 | 有未保存改动的标签直接关闭，只在状态栏说一句。外壳没有确认对话框框架 |
| 无行号栏 | `text_input` 不自带 |
| 无实时重新高亮 | 字符串里打字不立刻变色，要重开文件 |
| 无横向滚动 | 长行被裁剪 |
| 标签不可拖动/重排 | 未做 |

## 第四步：IDE 外观 ✅

### 做了什么

新增 `apps/desktop/src/menu_bar.rs`：File / Edit / View / Git / Window / Help 六个菜单，
每一项都是**命令注册表里的 id**（不是字符串标签）。

深色主题本来就有（`Theme::dark()`），这一步是验证它真的能用。

### 为什么只有六个菜单

改造前 Tauri 版有 12 个：`GitRune / File / Edit / View / Navigate / Code / Refactor / Build /
Run / Git / Tools / Window`。其中 **Code / Refactor / Build / Run 是 gitrune 主动剥离的代码
开发面**（README「What this is」），所以不做；Navigate / Tools 没有对应命令，不做空菜单。

**不做「画出来但是空的」菜单**——那比没有更糟。

### 菜单项与注册表绑定的测试

`every_menu_entry_names_a_command` 遍历所有菜单项，断言 `commands::by_id` 能找到对应命令。
这样删掉一个命令时，菜单项会当场测试失败，而不是变成点了没反应的死项。

另测：分隔符不在首尾、不连续出现；无仓库时 `available(false)` 会滤掉需要仓库的命令，
且不留下空标题。

### 端到端验收

**验收 1：元素树确认菜单栏存在**

```
menu-button-File, menu-button-Edit, menu-button-View,
menu-button-Git, menu-button-Window, menu-button-Help
菜单栏容器: menu-bar
```

点开 Git 菜单，运行时从注册表取名并带快捷键：

```
Commit    ⌘↩ | Push | Update Project | Fetch | New Branch | Merge Branch | New Tag | Worktrees
```

**验收 2：像素采样确认深色**

```
settings.toml: [appearance] theme = "dark"
背景采样: (25, 26, 28) = #191a1c
```
`#191a1c` 正是 `tokens.css` 的 `--bg-app`（Islands Dark）。

### 途中发现的一个真 bug：TOML 层级写错

我第一次写的是：

```toml
theme = "dark"     # 顶层，读不到
```

正确是：

```toml
[appearance]
theme = "dark"
```

`theme` 属于 `AppearanceSettings`。**设置写错层级不会报错，只会静默地用默认值**——
我是加了一句 `THEME-READ` 诊断才看出读到的是 `"light"` 而不是我写的 `"dark"`。

### 门禁

`cargo build` 零警告，`cargo clippy` 零警告，**245 个测试全绿**（menu_bar 4 个）。

### 留下的缺口

| 缺口 | 说明 |
|---|---|
| 菜单不可用键盘导航 | 无方向键/Enter 遍历 |
| 无 Alt 打开菜单 | 老版有 Alt 单键打开 |
| 深色只验证了背景色 | 语法色在深色下未逐 token 采样 |
| 无状态栏整合 | 现有状态栏在底部，未与菜单栏联动 |
