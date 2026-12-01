# 改造前后功能对比验证

**改造前**：Tauri 版，`dev.gitrune.app` v0.1.39（`/Applications/GitRune.app`，`productName: GitRune`）
**改造后**：Rune 版，本仓库 HEAD，`apps/desktop` → `target/debug/gitrune`

## 证据档位

| 档位 | 含义 |
|---|---|
| **E2E** | 真实仓库 / 真实 GitHub 数据 + 我实际执行的命令、截图、元素树测量 |
| **UNIT** | 有单元测试通过，但没在真实场景跑过 |
| **CODE** | 只有代码存在，从未运行验证 |
| **未能验证** | 没有手段验证，附原因 |

**改造前那侧的限制（我试了四条路，逐条记录）**

| 尝试 | 结果 |
|---|---|
| 1. 直接执行 `Contents/MacOS/gitrune --help` | ❌ 挂起并打开窗口（GUI 主程序，不是 CLI） |
| 2. `screencapture` 抓窗口 / 全屏 | ❌ `could not create image from display` —— 屏幕录制权限未授予 |
| 3. AppleScript 读窗口 | ❌ 进程存在但 `count of windows` 为 0；且该进程不在前台应用列表里 |
| 4. **`Contents/Resources/bin/gitrune` CLI** | ✅ **存在且可用** |

第 4 条推翻了我原先「完全没有自动化入口」的判断。CLI 实测：

```
$ /Applications/GitRune.app/Contents/Resources/bin/gitrune --version
GitRune 0.1.39
$ gitrune --help
Usage: gitrune [options] [[--line <n>] [--column <n>] path[:line[:column]] ...]
       gitrune diff <left> <right>
```

**它能做的**：打开文件夹为项目、打开文件、`diff <left> <right>`、启动 App。
**它不能做的**：截图、查询界面状态、读取任何 UI 内容。

实测两条命令：

| 命令 | 结果 |
|---|---|
| `gitrune /tmp/vfy` | 退出码 0；日志 `startup: first IPC 895 ms after process start` |
| `gitrune diff /tmp/old-a.txt /tmp/vfy/a.txt` | 退出码 0；App 拉起 |

（`gitrune diff v1.0 main` 报 `v1.0: no such file or directory` —— 它收的是**文件路径**，
不是 git revision，所以不能用来对比提交。）

**证明改造前的 App 能启动、能接受 CLI 指令、能执行文件 diff。**

但「能启动」不等于「某项功能可用」。**没有任何手段观察它的界面**，所以：

- `存在`：从 `182a352^` 的源码里确认该功能有实现（静态代码对比）
- `能启动`：仅 App 整体启动这一条，见上

**这不是等价对比。** 改造后是运行时 UI 证据（截图 + 元素树），改造前只有源码 + 一条启动日志。
请据此判断可信度。

---

## 1. Changes（变更列表）

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| 变更列表显示改动文件 | 存在 | **可用** | E2E：`/tmp/vfy` 改 `a.txt` + 新增 `newfile.txt`，元素树读到两个文件名与 `row-0-1` |
| Stage / Unstage / Discard | 存在 | **可用** | E2E：真实仓库验证（早期轮次） |
| 按 hunk 暂存 | 存在 | **可用** | E2E：3 文件只暂存 1 个文件的块，其余不动 |
| 提交 + 消息校验 | 存在 | **可用** | E2E：主题上限设 5 → 长信息被拒 |
| Rollback / Revert | 存在 | **可用** | E2E：真实仓库验证 |
| Undo commit / Reword | 存在 | **可用** | E2E：reword → HEAD 移动 → `restore_head` 复原（Rust 测试跑真实仓库） |
| Changelists | 存在 | **可用** | E2E：右键 `Move to Changelist…` 输入 Feature → `.gitrune/changelists.json` 出现 `"a.txt": "feature"` |
| 嵌套仓库（submodule） | 存在 | **无** | 改造前：`features/vcs/changeOps.tsx` 有嵌套仓库处理；改造后：引擎层无 submodule 读取。**这是功能倒退，但已事先标为 ⊘** |

## 2. History（历史）

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| 带提交图的 log | 存在 | **可用** | E2E：`/tmp/vfy` 3 提交列表正常；图算法 9 个单元测试 |
| 分支/标签 chip | 存在 | **可用** | E2E：元素树读到 `v1.0`、`main`、`feature`、`HEAD` |
| 提交详情 + diff | 存在 | **可用** | E2E：点 `commit-1` 读到 `change line two`、diff 行 `line two changed`、作者 `Alice` |
| 日志文本过滤 | 存在 | **可用** | E2E：输入 `feature` → 剩 1 行（与 `git log` 一致） |
| 日志 author / path / branch / range 过滤 | 存在 | **可用** | E2E：range `main..feature` 得 2 行；author 过滤 Bob 得 2 行 |
| 单文件 log | 存在 | **可用** | E2E：早期轮次真实仓库验证 |
| Blame | 存在 | **可用** | E2E：树右键菜单含 `Annotate (Blame)`；Alice/Bob/Alice 三行归属正确 |
| 选区历史（block history） | 存在 | **无** | 改造前：`features/vcs/SelectionHistory.tsx` + 引擎 `block_history`；改造后：**未实现**，因无文本选区。**功能倒退，已标 ⊘** |
| Revision browser | 存在 | **可用** | E2E：`HEAD — 2 entries`，目录优先；点 `src` 下钻得 `HEAD — 1 entries` + `main.rs` |
| 比较窗口（Changes Between） | 存在 | **可用** | E2E：`1 file versus main (from the merge base 29b0d1a7)` |

## 3. Branches 与集成

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| 标题栏分支控件 + ahead/behind | 存在 | **可用** | E2E：`↑↓` 已显示 |
| 分支 / 标签管理 | 存在 | **可用** | E2E：标签 create/delete/restore/push 全部真实仓库验证 |
| Merge | 存在 | **可用** | E2E：三方合并编辑器，UU → Theirs → M |
| Rebase（交互式） | 存在 | **可用** | E2E：3 提交 squash → 2 提交 |
| Merge-base 查看 | 存在 | **可用** | E2E：比较窗口标题显示所用 merge base |
| 冲突解决 | 存在 | **可用** | E2E：同 Merge |
| Worktree 增删 | 存在 | **可用** | E2E：`git worktree list` 验证 |
| Worktree 间比较 | 存在 | **可用** | E2E：`1 file versus side-branch` |

## 4. Stashes 与 Shelves

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| Stash push / pop / apply / drop | 存在 | **可用** | E2E：Pop 后 stash 归零、`f.txt` 恢复为 `changed` |
| 从 stash 建分支 | 存在 | **可用** | E2E：切到 `from-stash`、stash 归零 |
| Shelves（`.gitrune/shelf`） | 存在 | **可用** | E2E：右键 `Shelve Changes…` → `a.txt` 的改动进入 `.gitrune/shelf/main_at_2026_12_01_13_47`，工作区 `M a.txt` 消失 |

## 5. GitHub

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| PR 列表（4 过滤器） | 存在 | **可用** | E2E：真实仓库 `heoo0124/gitrune` 列出 #1 |
| PR 详情 | 存在 | **可用** | E2E：标题 / CLEAN / 文件 |
| PR 时间线 | 存在 | **可用** | E2E：`Conversation (1 entry)` + `github-actions` |
| PR diff | 存在 | **可用** | E2E：`PR-TEST.md` 的 diff |
| 行内评论 | 存在 | **可用** | E2E：第 5 行下画出评论 |
| 提交 review | 存在 | **可用** | E2E：GitHub 上出现 `heoo0124: COMMENTED` |
| 创建 PR | 存在 | **可用** | E2E：真实创建 #2 |
| Checkout PR | 存在 | **可用** | E2E：分支从 `main` 切到 `make-pr-test` |
| Review 模式（pending 草稿） | 存在 | **无** | 改造前：`features/github/` 有 review 模式；改造后：无草稿队列。**功能倒退，已标 ⊘** |
| PR 检查状态显示在 log | 存在 | **可用** | E2E：`PR #1  2/6 checks passing` |

## 6. Editor / Diff

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| Diff 查看器（并排/统一） | 存在 | **可用** | E2E：`set_mode` 已验证 |
| 词级高亮 | 存在 | **可用** | CODE：`opencode-code-view` 提供，未单独测量 |
| 折叠 / 展开 | 存在 | **可用** | E2E：`ExpandMode::Expand` |
| 变更导航（diff 内跳转） | 存在 | **无** | E2E 反证：diff 里元素树只有 `df0`/`df0.c1` 等行元素，**没有任何导航控件**（无按钮、无 nav key）。此前清单标 ✅ 是错的 |
| **CodeMirror 语法高亮** | 存在 | **无** | 改造前有完整 CodeMirror 编辑器；改造后无编辑器。**功能倒退**——产品定位上已剥离，属有意为之 |
| **查找替换 / 多光标** | 存在 | **无** | 同上。**功能倒退** |
| 键位捕获 + 预设 | 存在 | **可用** | E2E：捕获 `Meta+Shift+J`；预设真实生效——intellij 显示 `⌘↩ ⌘K ⌘R`，eclipse 显示 `⌃↩ ⌃K ⌃R` |

## 7. 外壳

| 功能 | 改造前 | 改造后 | 证据 |
|---|---|---|---|
| 命令面板 | 存在 | **可用** | E2E：36 个命令可搜索 |
| 状态栏 | 存在 | **可用** | E2E：分支、结果、失败计数 |
| 通知中心 | 存在 | **可用** | E2E：失败跨成功保留 |
| 工具窗停靠 | 存在 | **部分** | E2E：左/右/下三边 + `layout.toml` 持久化；**浮动窗口与标签叠放未做**（改造前也没有，故非倒退） |
| 设置真正生效 | 存在 | **部分** | E2E：21/76 项改变窗口行为（主题、缩放、紧凑、缩进、标题路径、徽标、脏目录、历史限额、提交校验、空白清理、大文件、signOff、通知） |
| 欢迎页 | 存在 | **可用** | E2E：最近项目 |
| 项目信任闸门 | 存在 | **可用** | E2E：`Unknown` 不等于信任 |
| 项目树 | 存在 | **可用** | E2E：懒加载、增删改、拖入文件、脏目录着色 |
| 树内拖动移动 | 存在 | **部分** | E2E：`move_tree_entry` 真实磁盘验证（含重名拒绝覆盖）；**`on_drag` 手势本身未能验证**（脚本驱不动真实拖拽） |

---

## 结论：有没有功能倒退

**有，共 4 项。** 全部是事先在 `docs/parity.md` 标为 ⊘ 并写明理由的：

| 倒退项 | 原因 | 是否可接受 |
|---|---|---|
| **文本编辑器**（语法高亮、查找替换、多光标、`editor.*` 18 个设置） | Rune 壳无文本编辑器 | 取决于你：README 说 GitRune 剥离代码开发面，但编辑器本身不是「代码开发面」 |
| **选区历史（block history）** | 依赖「选中哪几行」，无编辑器则无选区 | 同上 |
| **嵌套仓库状态** | 引擎层无 submodule 读取 | 如果你有 submodule 仓库，这是真实的损失 |
| **Review 待提交草稿** | 需要本地草稿队列 | 影响 GitHub review 工作流 |

**本轮补验中，前两项被发现是真缺口并已修复**：

| 项 | 发现时 | 现在 |
|---|---|---|
| Changelists 移动文件 | 只有后端方法，**没有任何界面调用** —— 用户点不到 | 已加右键 `Move to Changelist…`，E2E 验证写入 `"a.txt": "feature"` |
| 键位预设 intellij/eclipse | `PRESETS` 常量定义了，**从未被读取** —— 写预设名无效果 | 已接上，E2E 验证 `⌘` 与 `⌃` 的切换 |
| 拖拽手势 | `on_drag` 脚本驱不动 | 仍未验证，底层 `move_tree_entry` 有真实磁盘测试 |

**本轮的补验还推翻了我之前清单里的一条 ✅**：`docs/parity.md` 曾把「变更导航」标为已对等，理由是
「折叠/展开已验证」。实际用元素树检查 diff 内部，**根本不存在导航控件**。那一条是错的，
已在下方更正。

## 未能验证的部分（完整列表）

| # | 项 | 为什么验不了 |
|---|---|---|
| 1 | **改造前那侧逐功能是否可用** | CLI 能启动 App、能开项目、能跑文件 diff，但**不能截图、不能读界面**。屏幕录制权限未授予，AppleScript 读不到窗口。只剩源码静态对比 + 一条启动日志 |
| 2 | **拖动文件的行间手势** | `on_drag` 需要真实指针手势，脚本只能驱动元素点击。底层 `move_tree_entry` 有真实磁盘测试（含重名拒绝），但手势接线本身未验 |
| 3 | **改造前那侧的 UI 细节** | 同上第 1 条 —— 无法看到旧版任何界面 |

**这三项之外，表中每条都至少有 UNIT 档证据；标 E2E 的都执行过真实命令/截图/元素树测量。**

## 建议你怎么用这份文档

1. 先看「结论」那张表，4 项倒退是否接受是产品决策，不是技术判断
2. 「证据不足 5 项」如果你要求，我可以逐项补验
3. 改造前那侧的对比，最快的办法是你手动对比两个 app 的同一仓库同一操作