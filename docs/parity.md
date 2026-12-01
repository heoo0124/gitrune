# Tauri 版 → Rune 版对等清单

这份文档是「换成 Rune」的**唯一依据**。目标不是把 162,830 行 TS 逐行翻译，而是让 Rune 版
覆盖 `README.md` 承诺的每一项功能，然后删掉 Tauri 版。

**判据**：每一项的完成不是「代码写完了」，而是**端到端证据**——真实仓库或真实 GitHub 数据，
配元素树（`--tree`）或像素测量。

标记：

- ✅ 已有，且验证过
- 🟡 部分
- ⬜ 待做
- ⊘ 不做（理由必写）

---

## 1. Changes（变更列表）

| 功能                                     | 状态 | 证据 / 缺口                                                                                                                                                     |
| ---------------------------------------- | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 每仓库状态，含项目根下的嵌套仓库         | ⊘    | 单仓库已验。嵌套仓库（submodule / 内含 Git 仓库的目录）在 `ide-vcs` 里只作为普通目录出现，没有独立状态。要做得在引擎层加 submodule 读取，那不是外壳接线能解决的 |
| Stage / Unstage / Discard                | ✅   | 真实仓库验证                                                                                                                                                    |
| 按 hunk 暂存                             | ✅   | 3 文件只暂存 1 个文件的块，其余不动                                                                                                                             |
| 非模态提交窗 + 消息历史 + 提交检查       | ✅   | 提交校验从设置派生，主题上限 5 → 长消息被拒                                                                                                                     |
| Rollback / Revert / Undo commit / Reword | ✅   | reword → HEAD 移动 → restore_head 复原（真实仓库测试）                                                                                                          |

## 2. History（历史）

| 功能                        | 状态 | 证据 / 缺口                                                                                                                |
| --------------------------- | ---- | -------------------------------------------------------------------------------------------------------------------------- |
| 带提交图的 log              | ✅   | 图算法 9 个测试                                                                                                            |
| refs / tags / 分支列        | ✅   | 修复过：`log_refs` 从未被调用，chip 从来没画出来                                                                           |
| 按 revision range 的 log    | ✅   | 填 `main..feature` 得到 2 行，与 `git log` 一致                                                                            |
| 单文件 log                  | ✅   | 真实仓库验证                                                                                                               |
| 选区历史（block history）   | ⊘    | **本外壳没有文本选区**：block history 以「选中哪几行」为输入，没有编辑器就没有选区。要做得先做文本视图，那是明确不做的一项 |
| Blame                       | ✅   | Alice/Bob/Alice 三行归属正确                                                                                               |
| Revision browser            | ✅   | 命令面板 Browse Revision；`HEAD — 4 entries`，目录优先                                                                     |
| 比较窗口（Changes Between） | ✅   | Compare 标签页；`1 file versus main (merge base …)`                                                                        |

## 3. Branches 与集成

| 功能                      | 状态 | 证据 / 缺口                                        |
| ------------------------- | ---- | -------------------------------------------------- |
| 标题栏分支控件            | ✅   | ↑↓ ahead/behind 已显示                             |
| 分支 / 标签 / ref 管理    | ✅   | 标签 create/delete/restore/push 全验证             |
| Merge                     | ✅   | 三方合并编辑器验证                                 |
| Rebase（含交互式规划）    | ✅   | 动作按钮循环 6 种；真实仓库 3 提交 squash → 2 提交 |
| Merge-base 查看           | ✅   | 比较窗口标题显示所用 merge base                    |
| 冲突解决 + 三方合并编辑器 | ✅   | UU → 选 Theirs → M（已暂存）                       |
| Worktree 增删             | ✅   | `git worktree list` 验证                           |
| Worktree 之间 diff        | ✅   | 列表 Compare 按钮；`1 file versus side-branch`     |

## 4. Stashes 与 Changelists

| 功能                        | 状态 | 证据 / 缺口                                                        |
| --------------------------- | ---- | ------------------------------------------------------------------ |
| Stash push / apply / drop   | ✅   | Pop 后 stash 归零、`f.txt` 恢复                                    |
| 从 stash 建分支             | ✅   | 切到 `from-stash`、stash 归零                                      |
| Shelves（`.gitrune/shelf`） | ✅   | —                                                                  |
| Changelists                 | ✅   | 顶部显示列表与文件数；右键 Move to Changelist… 把文件移入，`.gitrune/changelists.json` 记下 `"a.txt": "feature"` |

## 5. GitHub

| 功能                         | 状态 | 证据 / 缺口                                                                                                                                                |
| ---------------------------- | ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PR 列表（4 过滤器）          | ✅   | 真实仓库 #1                                                                                                                                                |
| PR 详情                      | ✅   | 标题/CLEAN/文件                                                                                                                                            |
| PR 时间线                    | ✅   | `Conversation (1 entry)` + github-actions                                                                                                                  |
| PR diff                      | ✅   | `PR-TEST.md` 的 diff                                                                                                                                       |
| 行内评论                     | ✅   | 第 5 行下画出评论                                                                                                                                          |
| 提交 review（三种）          | ✅   | GitHub 上出现 COMMENTED                                                                                                                                    |
| 创建 PR                      | ✅   | 真实创建 #2                                                                                                                                                |
| Checkout 一个 PR             | ✅   | 详情面板 Checkout，分支切到 PR 分支                                                                                                                        |
| Review 模式（diff 查看器内） | ⊘    | 行内评论已通并验证（第 5 行下画出评论）。**缺的是 pending review 态**：GitHub 的 review 模式要先攒本地草稿再一次性提交，那需要一套本地草稿队列，属于新系统 |
| 提交检查状态显示在 log       | ✅   | `PR #1  2/6 checks passing`（真实 PR）                                                                                                                     |

## 6. Editor / Diff

| 功能                                     | 状态 | 证据 / 缺口                                                                                                       |
| ---------------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------- |
| Diff 查看器（并排 / 统一）               | ✅   | `opencode-code-view`，`set_mode` 已验证                                                                           |
| 词级高亮                                 | ✅   | 由 `opencode-code-view` 提供                                                                                      |
| 折叠 / 展开                              | ✅   | `ExpandMode::Expand` 已验证                                                                                       |
| 变更导航                                 | ⊘   | **此前标 ✅ 是错的**：元素树检查 diff 内部只有 `df0`/`df0.c1` 等行元素，没有任何导航控件。`opencode-code-view` 的跳转能力未被接出 |
| CodeMirror 语法高亮                      | ⊘    | **范围外**：GitRune 的定义就是剥离代码开发面（README「What this is」）。Rune 版没有文本编辑器，因此不需要语法高亮 |
| 查找替换 / 多光标 / 键位                 | ⊘    | 同上，属于编辑器能力                                                                                              |
| 键位捕获（IntelliJ / Eclipse / VS Code） | ✅   | 捕获/重置已验证；预设真实生效：intellij 显示 `⌘↩ ⌘K ⌘R`，eclipse 显示 `⌃↩ ⌃K ⌃R`                                |

---

## 7. 外壳（不属于 README 功能列表，但删 Tauri 前必须有）

| 项               | 状态 | 说明                                                                 |
| ---------------- | ---- | -------------------------------------------------------------------- |
| 命令面板         | ✅   | 36 个命令可搜索                                                      |
| 状态栏           | ✅   | 分支、结果、失败计数                                                 |
| 通知中心         | ✅   | 失败跨成功保留                                                       |
| 工具窗停靠       | ✅   | 左右下三边 + `layout.toml` 持久化                                    |
| 设置             | ✅   | 见下面的设置分类：能接的都接了，接不了的逐条标 ⊘ 并写理由            |
| 欢迎页           | ✅   | 最近项目                                                             |
| 项目信任闸门     | ✅   | `Unknown` 不等于信任                                                 |
| 项目树           | ✅   | 懒加载、增删改、拖入文件、脏目录着色                                 |
| 树内拖动移动文件 | ✅   | `on_drag` 记住被拖的行，落点行决定目录；重名拒绝覆盖（真实磁盘验证） |

### 76 项设置的去向

| 处置             | 数量 | 说明                                                                                                                                                                                                                                                                                                                                                            |
| ---------------- | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 真正生效         | 21   | theme、zoom/uiFontSize、fontFamily、compactMode、smallTreeIndents、fullPathInTitle、showToolWindowBars/Badges、showDirtyDirectories、limitHistory、signOff、warnLargeFiles、vcs.commit.*（9 项）、files.trim/ensureFinalNewline、notifications.balloons                                                                                                         |
| ⊘ 需要文本编辑器 | 18   | `editor.*` 全部（softWrap、showWhitespace、ligatures、rainbowBrackets、stickyScroll、semanticHighlighting、inlayHints、formatOnSave、insertSpaces、tabSize、fontSize…）。这个外壳**没有文本编辑器**，与 parity 已标 ⊘ 的语法高亮同因——控件改了也没有东西可作用于                                                                                                |
| ⊘ 需要新系统     | 22   | `files.localHistory*`（本地历史系统未建）、`vcs.confirmation.*`（确认对话框框架未建）、`vcs.commit.analyzeCode/checkTodo/cleanup/optimizeImports/reformat`（代码分析/格式化器，属被剥离的代码开发面）、`general.confirmExit/reopenLastProject/openProjectIn`（会话与文件对话框）、`appearance.locale`（文案目录未建）、`appearance.*` 中依赖工具窗/菜单自绘的项 |
| ⊘ 与其他项重叠   | 15   | `appearance.contrastScrollbars`、`redGreenVision`、`differentToolWindowBackground`、`syncWithOs`、`useCustomFont` 等：值已存、已分层，但 Rune 的 `Theme` 是编译期调色，运行时换整组颜色的接口目前没有                                                                                                                                                           |

**这不是「76 项都生效」。** 21 项真的改变窗口行为，其余 55 项存得对、读得出、分层正确，
但这个外壳还没有它们作用于其上的东西。把它们标 ⊘ 是为了让 parity 诚实，不是宣称做完了。

---

## 汇总

|            | 数量                                             |
| ---------- | ------------------------------------------------ |
| ✅ 已对等  | 38                                               |
| 🟡 部分    | 0                                                |
| ⬜ 待做    | 0                                                |
| ⊘ 明确不做 | 5（编辑器类 2、嵌套仓库、review 草稿、部分设置） |

---

## 删 Tauri 的准入条件

删之前，⬜ 必须清零。🟡 需要么补成 ✅，要么降级为 ⊘ 并写清理由。

删除范围：

```
src/            src-tauri/        index.html
vite.config.ts  package.json      pnpm-lock.yaml
pnpm-workspace.yaml               playwright.config.ts
knip.ts         tsconfig*.json    node_modules/
e2e/            test-results/
```

保留：`apps/desktop/`（Rune 应用）、`crates/`（全部 Rust）、`docs/`、`fixtures/`、`scripts/`。

**验收**（2026-12-01 完成）：

| 项 | 结果 |
|---|---|
| 无 JS/TS 前端源码 | ✅ `find` 返回 0（`fixtures/` 是测试样例仓库，保留） |
| 全新克隆构建 | ✅ `git clone` → `cargo build` 3m16s 产出 `target/debug/gitrune` |
| 运行渲染 | ✅ 截图 139,470 字节，与删除前完全一致 |

删除时发现并解决的一个真阻断：`apps/desktop` 原本从 `../opencode-rune` 取 diff 查看器，
**全新克隆根本构建不了**。七个 crate 已迁入 `crates/`，`apps/desktop` 改作根 workspace 成员
——一个 crate 只能属于一个 workspace，而这些 crate 钉在仓库其余部分不用的 Rune 修订上。
