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
| 滚动不联动 | `editor_scroll` 字段有，但尚未接滚动事件；当前总是显示顶部 |
| 无横向滚动 | 长行被裁剪 |
| 无选区/光标 | 第二步 |
| 大文件保护 | >8MB 拒绝打开（`read` 里） |

---

## 第二步：可编辑 ⬜ 未开始

## 第三步：标签页 ⬜ 未开始

## 第四步：IDE 外观 ⬜ 未开始
