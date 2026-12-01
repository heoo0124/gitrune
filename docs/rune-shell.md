# GitRune 的 Rune 外壳

`apps/desktop` 是 GitRune 的第二个外壳：用 [Rune](https://github.com/anomalyco/rune) 的
GPU 渲染替代 Tauri 的 WebView。它和 `src-tauri` 共用同样的后端 crate，但没有一行 TypeScript。

## 为什么是独立 workspace

`apps/desktop/Cargo.toml` 声明了自己的 `[workspace]`。这不是偏好，是必须：

```toml
[patch.crates-io]
winit = { git = "anomalyco/rune", rev = "…" }
wgpu-hal = { ... }
naga = { ... }
parley_engine = { ... }
```

Rune 需要打过补丁的 `winit`/`wgpu-hal`/`naga`/`parley_engine`，Tauri 用发布版。两套依赖图
**不能一起解析**。分成两个 workspace 后：

```sh
cd apps/desktop && cargo build     # Rune 外壳
cargo check -p gitrune             # Tauri 外壳
```

两者互不干扰，可以同时存在。

## 模块

每个模块一个职责，逻辑与绘制分离——纯逻辑有测试，视图只画。

| 模块             | 职责                                            | 测试 |
| ---------------- | ----------------------------------------------- | ---- |
| `git.rs`         | 所有仓库读取与写操作，消息校验规则              | —    |
| `app.rs`         | 全部状态与动作                                  | —    |
| `groups.rs`      | 变更列表的形状（分组/目录树/深度）              | 14   |
| `graph.rs`       | 提交图泳道算法                                  | 9    |
| `log.rs`         | 提交历史读取与日期格式化                        | 8    |
| `theme.rs`       | 配色，逐值抄自 `src/styles/tokens.css`          | —    |
| `branches.rs`    | 分支读取、切换、新建                            | —    |
| `merge.rs`       | 合并与冲突解决                                  | —    |
| `history_ops.rs` | cherry-pick / revert / reset                    | —    |
| `push.rs`        | push / pull / fetch（同一个 worker 形状）       | —    |
| `shelf.rs`       | IDEA 的 shelve/unshelve（`.gitrune/shelf`）     | —    |
| `history.rs`     | 提交消息历史（`.gitrune/commit-messages.json`） | —    |
| `credentials.rs` | HTTPS 凭据提示（askpass 服务器）                | —    |
| `views/`         | 十个区域的绘制                                  | —    |

**规则**：`views/` 不直接调 `ide-vcs`；所有仓库操作在 `app.rs` 的方法里，视图只调 app。

## 与 Tauri 版共享什么

**共享**：所有 `crates/ide-*`（`ide-vcs`、`ide-core`、`ide-ssh`），以及 `.gitrune/` 目录下的
每项目状态文件（`changelists.json`、`commit-messages.json`、`shelf/`）。两个外壳写同一批文件，
用户换外壳不丢状态。

**不共享**：`src/`（React）与 `apps/desktop/src`（Rune）。UI 层是两份独立实现。

**借来的**：`opencode-rune` 的 `opencode-code-view` 提供 diff 渲染（`DiffViewer` +
`DiffDocState`），`opencode-ui` 提供调色板。这两个是可嵌入的 crate，不是 fork。

## 踩过的坑

以下每条都真实发生过，附症状，避免重复。

### 1. 菜单丢弃了 `Menu::build` 的返回值

```rust
// 错：菜单能显示，点击无反应
menu.build(k, layer);
trigger

// 对：`build` 返回的锚点包装是菜单位置的依据
menu.trigger(button).build(k, layer)
```

症状最迷惑的地方是**菜单列出来了，但按不动**——因为锚定的浮层没有锚。

### 2. overlay 层被重建，工具栏推入的菜单丢了

```rust
// 错：末尾又建了一个层
rune_kit::root(base, views::menu::layer(app, ...))

// 对：累积一个 layer 传下去
let mut layer = views::menu::layer(app, ...);
let title = views::titlebar::build(app, ..., &mut layer);
rune_kit::root(base, layer)
```

这个坑我犯了两次。写新菜单时先检查 `root` 拿到的是不是累积的那个层。

### 3. `El::autofocus` 只对 modal 有效

普通窗口里加了 `autofocus` 不起作用，光标永远不在输入框里，打字全丢。

正确做法是 `poll` 里 `tx.focus_when_shown(key, false)`——`Dialog` 打开时也一样，虽然那时
`autofocus` 理论上可用，但**包装层不可聚焦，真正可聚焦的是里面的 `input`**，所以还是走
`focus_when_shown` 按 key 找。

**传 key 不要传路径**：`focus(…, "x/input")` 匹配不到，`focus(…, "x")` 才会去找子元素。

### 4. 目录树递归没消耗路径分量 → 栈溢出

```
thread 'main' has overflowed its stack
```

先建 `Dir` 树再走，深度由路径长度决定，不会失控。

### 5. 列的深度被加了两次

`flatten` 递归时传 `depth + 1`，文件行又加一次，导致嵌套文件和父目录同级。这是写测试时发现的，
肉眼看不出来。

### 6. 结果行被压成 14 点，文字全被裁掉

推送成功了但界面什么都不显示。`tree` 里能看到：

```json
{"text": "branch 'main' set up to track 'origin/main'.",
 "rect": [12.0, 658.81, 228.87, 14.38]}   ← 14pt 装不下 11.5pt 文字
```

给固定高度 + `truncate()`。**截图看不出来，量坐标才看得出来**。

### 7. 未跟踪文件被算进 Unstaged

只有 git 已跟踪的文件才有暂存/未暂存之分。用 `!`/`?` 排除。

### 8. GUI 进程挂在测试命令里

测试 askpass helper 时环境变量名写错，`run_helper()` 返回 `None`，**程序进了 GUI 分支并挂了
20 分钟**。

```sh
# 错的（变量名是猜的，于是启动窗口）
GITRUNE_ASKPASS_PORT=1 ./gitrune "Password:"

# 对的（真实变量名，且 < /dev/null 保证不阻塞）
OPENIDEA_ASKPASS_PORT=1 OPENIDEA_ASKPASS_TOKEN=x ./gitrune "Password:" < /dev/null
```

**规则：任何可能启动 GUI 的命令必须带后台/超时/< /dev/null，不能让它在前台等。**

### 9. 拿工作目录当破坏性操作的试验场

测 Rollback 时把自己刚写的功能代码回滚了（功能是对的，代码没了）。

**规则：提交、回滚、reset、rebase 这些只在 `/tmp` 的临时仓库上测。**

### 10. 测「大 diff」用的是 1 行文件

早先怀疑 diff 渲染坏了（只有 20 个布局节点），其实是输入只有一行。**验证渲染要选有内容的输入。**

## 线程模型

**同步、就地**：`git status`、`git log`、`git show`、`git tag`、`git branch` 改名/删除、冲突接受。
这些都只碰一两个文件，卡顿不可察觉。

**后台线程 + 唤醒**：凡是写工作区或走网络的——commit、push、pull、fetch、checkout、merge、
cherry-pick、revert、reset、shelve。形状统一：

```rust
thread::spawn(move || {
    let repo = Repo::discover(&root)?;   // 自己的句柄
    …                                     // 干活，收集输出行
    *state.lock() = outcome;              // 结果放进 Arc<Mutex<…>>
    waker();                              // 叫醒窗口
});
```

**为什么每个 worker 自己 `Repo::discover`**：外壳持有的 `Repo` 缓存了 `gix::Repository`，
不是 `Send`，无法跨线程。重新 discover 比共享更简单，也是唯一正确的选择。

`poll` 每帧读这些 `Arc<Mutex<_>>`，读到非 `Running` 就更新 UI 并清掉句柄。

## 凭据链路

`git` 要密码时会把 `GIT_ASKPASS` 指的程序跑起来。这里的做法：

1. `setup` 里启动 `AskpassServer`，把 `env()` 装进 `ide-vcs`（每个 git 子进程都会带上）
2. `main()` **第一件事**是 `run_helper()`——git 调起来时走这条，答完就退出，不建窗口
3. 服务器回调把提问放进 `Arc<Mutex<Option<Pending>>>` 并 `waker()`
4. `poll` 看到就开对话框；回答经 `AskpassServer::answer` 回给阻塞中的 git

HTTPS 会问两次（用户名、密码），所以对话框会出现两次。记住的答案由 `git_creds` 在命令成功后落盘。

## 配色

`theme.rs` 的每个值逐字抄自 `src/styles/tokens.css`，改一个值要对齐两处。

`rune-kit` 的控件用 `Theme::kit()` 构建配色，所以按钮、复选框、菜单都是 GitRune 的灰而不是
设计系统默认的灰。**`Menu` 用 `layer_01` 作为表面色**（`menu/mod.rs:423`），所以那个字段必须是
`--bg-popup`。

## 快捷键

| 键           | 动作                        |
| ------------ | --------------------------- |
| ⌘K           | 光标到提交消息              |
| ⌘↩           | 提交                        |
| ⌘1 / ⌘2 / ⌘3 | Local Changes / Log / Shelf |
| ⌘R           | 刷新                        |
| ↑ ↓          | 移动当前列表的选中行        |

## 验证方式

没有单元测试覆盖的部分，用 headless 渲染验证：

```sh
# 静态截图
cargo run -- /path/to/repo --snap out.png

# 按脚本操作后截图；--realtime 让虚拟时间跟上真实时钟（等后台操作完成）
cargo run -- /path/to/repo --script steps.json --realtime --at 8 --snap out.png

# 元素树，比截图可靠：能量出文字被裁、行没缩进这类问题
cargo run -- /path/to/repo --tree tree.json --snap out.png
```

`--tree` 输出的每个元素带 `rect`、`key`、`role`、`text`。**看截图会漏的问题，量坐标能抓到。**

## 设置：存了不等于生效

`SettingsStore` 有 276 个字段，Rune 外壳暴露 76 个。**但暴露 ≠ 生效**——一个设置写了文件却没人读，
用户改了看不到任何变化，这比没有这个设置更糟。

下列 17 个真正接线，每一条都做过端到端验证（括号里是验证手段）：

| 设置                                     | 生效位置                | 验证                                |
| ---------------------------------------- | ----------------------- | ----------------------------------- |
| `appearance.theme`                       | `Theme::for_setting`    | 背景采样 `#f7f8f9`                  |
| `appearance.zoom`                        | `Cx::zoom`              | 150% 时树行宽 241.78 → 161.11       |
| `appearance.compactMode`                 | `Metrics::for_settings` | 树行高 24.0 → 20.0                  |
| `appearance.uiFontFamily`                | `Tx::set_font_families` | 不存在的字体回退不崩                |
| `appearance.showToolWindowBars`          | `views::bars`           | 元素 `bar-tree` 有/无               |
| `appearance.showToolWindowBadges`        | 工具窗标签              | 数字 6 = `git status` 6 行          |
| `vcs.showDirtyDirectories`               | 项目树着色              | 像素 `(0,0,0)` → `(0,51,179)`       |
| `vcs.limitHistory` / `historyLimit`      | `reload_log` 截断       | 5 个提交限制 2 → 只剩 `commit-0..1` |
| `vcs.git.signOff`                        | `Repo::commit`          | —                                   |
| `vcs.git.warnLargeFiles` / `largeFileMb` | 提交前拦截              | 2MB 文件被拒                        |
| `vcs.commit.*`（5 项）                   | `MessageRules`          | 主题上限 5 → 长信息被拒             |
| `files.trimTrailingWhitespace`           | 提交前清理              | 索引里是清理后的内容                |
| `files.ensureFinalNewline`               | 同上                    | 空文件保持空                        |

**没接线的 59 个**分两类：

- **需要新界面**：编辑器类（`softWrap`、`showWhitespace`、`ligatures`…）——这个外壳没有编辑器
- **需要新系统**：`localHistory*`、`statusBarWidgets`、`mainToolbar`

## 明确不做的

- **浮动窗口 / 面板标签叠放**：需要窗口管理器。与其做一个背后没有实现的拖拽手势，不如不做
- **文档 Markdown 渲染**：PR 正文按纯文本显示前几行

## 日志

过滤器是 text / author / path / branch 四项，全部交给 `ide-vcs` 的 `LogQuery` 执行（不是本地筛），
所以能在仓库层面用上 git 的索引。过滤为空时提示的是「没有匹配」而不是「没有提交」——对一个刚输入
过滤词的人说后者是误导。

## 已接线的后端能力

`ide-vcs` 有一批公开方法外壳从未调用，每一条都是一个「功能存在但用户碰不到」：

| 能力                                                                      | 现状                                           |
| ------------------------------------------------------------------------- | ---------------------------------------------- |
| `operation` / `abort_operation` / `continue_operation` / `skip_operation` | ✅ 进行中的 merge/rebase 有横幅，三个出口      |
| `stashes` / `stash_apply` / `stash_drop`                                  | ✅ Shelf 页显示 git 原生 stash，Pop/Apply/Drop |
| `tags` / `create_tag` / `delete_tag` / `restore_tag` / `push_tag`         | ✅ 日志菜单里完整                              |
| `log_refs`                                                                | ✅ 日志的分支/标签 chip                        |
| `blame`                                                                   | ⬜                                             |
| `undo_commit` / `reword`                                                  | ⬜                                             |
| `interactive_rebase`                                                      | ⬜                                             |
| `stash_push` / `stash_branch`                                             | ⬜                                             |
| `apply_patch` / `stage_patch` / `create_patch`                            | ⬜                                             |

## 项目树

- **拖入外部文件**：从文件管理器拖到树下即可复制进去，落点是拖到的那个文件夹（拖到文件上则
  落在它的同级）。**重名不覆盖**，改成 `name (2).ext`——静默覆盖会丢用户没同意丢的东西。
- **树内拖动移动**：未做
- **GitHub 时间线**：数据已读，界面只画了文件与检查项，没画对话
- **提交签名状态面板**
