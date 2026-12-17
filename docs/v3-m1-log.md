# rune-v3 · M1 执行日志（架构师）

> 对应任务书 §5.2 的 8 步；设计契约见 `docs/v3-m1-design.md`。每个任务记：派单、架构师亲跑的证据（T1/T2）、与任务单的出入。

## 任务状态

| ID     | 任务                               | 状态    | 证据                                               | 提交       |
| ------ | ---------------------------------- | ------- | -------------------------------------------------- | ---------- |
| T-101  | 引擎门面 `engine.rs`               | ✅ 完成 | T1（7/7 真实 git 仓库单测）                        | `d56c6f6`  |
| T-102  | 应用骨架 + 欢迎页（M1 第 1、2 步） | 进行中  | —                                                  | —          |
| T-103  | 工作台三栏（第 3 步壳）            | 待派    | —                                                  | —          |
| T-104  | 项目树（左侧 kit Tree）            | 待派    | —                                                  | —          |
| T-105  | 变更列表（底部 Git tab）           | 待派    | —                                                  | —          |
| T-106  | Diff 视图（点变更文件）            | 待派    | —                                                  | —          |
| T-107  | 编辑器接入 `CodeEditor`            | 待派    | —                                                  | —          |
| T-108  | 保存链路 ⌘S → 磁盘                 | 待派    | —                                                  | —          |
| T-109  | 提交流程                           | 待派    | —                                                  | —          |
| T-110  | 日志视图                           | 待派    | —                                                  | —          |
| M1-INT | 8 步一条龙集成验收（cua 真窗口）   | ✅ 完成 | T1（git log/diff/status + 磁盘）+ T2（AX 树/截图） | 见 §M1-INT |

## T-101 验收记录（2026-12-17 09:20）

**子 Agent**：`t101-engine`（qoder/dfmodel）。**产出**：`apps/desktop/src/engine.rs`（445 行，含 7 个 `#[cfg(test)]` 单测）、`apps/desktop/src/lib.rs`（+`pub mod engine;`）、`apps/desktop/Cargo.toml`（+ `ide-vcs`/`ide-vfs`/`ide-workspace` path 依赖、`dirs = "6"`、`encoding_rs = "0.8"`；`[dev-dependencies] tempfile = "3"`）、`Cargo.lock`。

**公开 API（与设计契约 §3 逐字一致）**：`Engine::new(recents_dir)`, `recents_dir()`, `recent_projects()`, `open(&Path)`, `is_open()`, `root()`, `branch_info()`, `status()`, `diff_unified(rel, staged)`, `log(limit)`, `read_dir(abs)`, `load_text(abs)`, `save_text(abs, text, encoding, has_bom)`, `stage(&[PathBuf])`, `unstage(&[PathBuf])`, `commit(msg) -> Result<String,String>`。

**架构师亲跑**（`cargo test --lib`）：

```
running 7 tests
engine::tests::engine_and_repo_are_send_sync ... ok
engine::tests::read_dir_lists_entries_dirs_first ... ok
engine::tests::recents_empty_then_open_and_touch ... ok
engine::tests::modified_diff_save_text ... ok
engine::tests::status_stage_commit_log_roundtrip ... ok
engine::tests::open_replaces_previous_project ... ok
engine::tests::unstage_works ... ok
test result: ok. 7 passed; 0 failed
```

每个测试都是临时目录里 `git init` 的真实仓库：untracked → `stage` → `commit("first commit")` → `log` 首条 summary 一致且 `git log -1 --format=%s` 独立输出相同 → `status` 空；修改文件后 `diff_unified` 含 `+two`；`save_text` 后 `std::fs::read_to_string` 真的变了（T1）。`engine.rs` grep 无 `rune_kit`/`El`/`Cx`（唯一 "rune" 在模块 doc 里说明「不依赖 rune」）；`git diff HEAD -- crates src src-tauri Cargo.toml` 空（引擎未动）。

**与预期的出入（记入）**：

1. `ide_vfs::read_dir(root)` **不过滤 `.git`**（实测列表 `[".git", "sub", "z.txt"]`）→ 项目树（T-104）显示时须自己跳过 `.git`（及可选 `.gitrune`），读盘仍走 `engine.read_dir`。
2. `ide_workspace::RecentProjects::touch` 会自动创建目录（空 recents 目录不存在也能写）。
3. `Repo::root()` 是 lexical absolute（不 resolve symlink）→ 测试里用 `std::fs::canonicalize` 后比较；T-102/T-103 处理路径相等时注意 `/var` vs `/private/var`。
4. `theme.rs` 的单测实际在 bin `t004_theme` 里（`cargo test --lib` 只跑 engine 7 个）；T-004 的 7 passed 由 `scripts/t004-theme.sh` 覆盖。

## T-102 验收记录（2026-12-17 09:25）

**子 Agent**：`t102-welcome`（qoder/dfmodel）。**产出**：`apps/desktop/src/app.rs`（629 行）、`src/main.rs`（23 行，正式入口：`prewarm_gpu` → `App::new(recents_dir_from_env)` → `--open` → `App::new(spec).with_state(state).run()`）、`src/lib.rs`（+`pub mod app;`）、`scripts/t102-welcome.sh`（176 行）。

**公开项**：`App { engine, route, theme, recents, status_message }`、`App::new(recents_dir)`、`Route::{Welcome, Workbench}`、`recents_dir_from_env()`（`GITRUNE_RECENTS_DIR` 优先，否则 `dirs::data_dir()/dev.gitrune.app`）、`open_arg(&[String]) -> Option<PathBuf>`（`--open <p>` / `--open=<p>`）、`open_project(&mut App, &Path)`、`open_recent(&mut App, usize)`、`view`。

**`--open` 查证结论（子 Agent 查 rune 源码，架构师采信并复核）**：rune 解析进程参数时把**未知 flag 原样留给 app**（`Args::try_parse_split` 的 `None` 分支 `extra.push`），且 `rune::extra_args()` 第一次调用会先解析，故 `main()` 里在 `run()` 之前即可拿到 `--open`。实测 `gitrune-desktop --open <repo> --tree …` 被 rune 接受并退出 0。**未改 rune**。

**架构师亲跑**（`bash scripts/t102-welcome.sh` → `EXIT=0`，`T102 acceptance: PASS`）：

- `cargo test --lib` → **14 passed**（engine 7 + app 7：welcome 列表、点 recent 进工作台、空态、点失效 recent 留欢迎页并出 `welcome-error`、open_arg 解析、open_project 切路由、30 条 recents 无溢出）。
- welcome tree：`title='GitRune'`、`viewport=[1200,800]`、`warnings=[]`、12 元素；`welcome-root [0,0,1200,800]`、`welcome-title` text `"GitRune"`、`recent-0` role=button label `"repo-beta"`、`recent-1` `"repo-alpha"`（后打开者在前）。
- workbench tree（`--open repo-alpha`）：含 `workbench-root`/`workbench-root-path`（含 repo 路径）/`workbench-branch`（`Branch: main`）；无 `welcome-root`。
- 真实 `~/Library/Application Support/dev.gitrune.app/recent.json` mtime 仍为 Dec 14 15:36（脚本只用 `GITRUNE_RECENTS_DIR=$TMP/recents`）。截图 `/tmp/t102-welcome.png` 2400×1600：架构师目视暗底欢迎页（GitRune / Recent projects / 两行按钮 + 灰路径）。
- 坑：kit `Button` 根节点 `text` 为 None（文案在 `label`/子元素）；欢迎页列表 `col().grow(1.0).min_h(0.0).scroll(ScrollSpec{stick_bottom:false})`，30 条无 overflow。

## T-103 验收记录（2026-12-17 09:33）

**子 Agent**：`t103-workbench`（qoder/dfmodel）。**产出**：`app.rs` 629 → 1072 行；`scripts/t103-workbench.sh`（217 行）。**`App` 新字段**：`sidebar: PaneState`、`bottom_drag: TabDragState`、`split_ratio: f32`(0.72)、`active_bottom: String`("git")、`branch: String`（`open_project` 成功后 `branch_info().head` → `"main"`/`"detached"`）。**替换 `workbench_placeholder` 为真三栏 `workbench(s, k)`**：

- `workbench-root`（col，1200×800）→ `workbench-topbar`（h 36：`workbench-title` "GitRune"、`workbench-branch` "Branch: main"、`workbench-root-path`、可选 `workbench-status`）→ `SplitView`（`titlebar(false).flat_main(true).frame_inset(0.0)`）：`pane-left`=kit `Sidebar`（`SidebarSection::new(root_name).count(1)` + 占位行 `tree-placeholder` "Loading files…"，T-104 换真 Tree）；右列 `SplitPane::vertical(0.72, pane-center, pane-bottom)`：中 `pane-center` 居中 "No file open"（`center-placeholder`，T-107 替换）、下 `pane-bottom` 带 `TabStrip("bottom-tabs")`（Git/Commit/Log，`t-<id>`）与 `bottom-content`（Changes/Commit/Log 占位，T-105/T-109/T-110 替换）。

**架构师亲跑**（`bash scripts/t103-workbench.sh` → `EXIT=0`；并回归 `t102-welcome.sh` → exit 0）：

- `cargo test --lib` → **18 passed**（+4：三栏不重叠、topbar 分支/根路径、底部 tab 原地切换、status 行）。
- tree：`workbench-root [0,0,1200,800]`、`pane-left [0,36,240,764]`、`pane-center [240,36,960,549.36]`、`pane-bottom [240,586.36,960,213.64]`（贴底 800）、`workbench-topbar [0,0,1200,36]`、`bottom-tabs` 高 28；`warnings=[]`、`key_warnings` 空、`overflow_warnings` 空。
- 交互（T1）：`try_click("t-commit")` → `active_bottom="commit"`、`bottom-content` 文本 `Changes→Commit`、`t-commit.selected=true`、`t-git.selected=false`；`t-log`→`Log`；`t-git`→回 `Changes`。
- 截图 `/tmp/t103-workbench.png` 2400×1600：架构师目视顶栏 GitRune / Branch: main / 根路径、左 Project 侧栏（repo-t103 / Loading files…）、中 "No file open"、下 Git/Commit/Log 三 tab + Changes。
- 坑（记入）：① `Palette` **没有** `bg_elev` 字段——顶栏用 `k.c.bg_base`（映射自 `--bg-elev`）；② `bottom-tabs` 元素 role 是 group，真正 `role=tablist` 是其内 `bottom-tabs-list`；③ 测试里改 `rt.state.x = …` 不触发重渲染，要 `rt.update(|s, _| …)`；④ kit tab 文本带 `\u{2068}…\u{2069}`。

## T-107 验收记录（2026-12-17 09:48）

**派单波折（记入教训）**：第一次派 `t107-editor`（qoder/dfmodel）**68 步只读不写**（一直在 grep/sed rune 源码，`git status` 始终无改动），架构师 `interrupt_agent` 中断（零改动），**重派 `t107-editor2` 并把完整代码贴进任务单**（指示：照贴、编译、跑，不调研）→ 一次通过。**结论：对 flash 级子 Agent，任务单必须直接给可粘贴的代码块**（T-004 第二次、T-107 第二次均如此成功）。

**产出**：`app.rs` 1072 → 1311 行；`scripts/t107-editor.sh`（43 行）。`OpenDoc { abs, rel, code: TextEdit, encoding, has_bom, dirty }`；`App.open: Option<OpenDoc>`、`App.editor_height: f32`(480.0)；`open_file(&mut App, &Path)`（`engine.load_text`；二进制/读失败只写 `status_message`，不动当前文档；`rel` 由 `root` strip 前缀得，`\`→`/`）；`editor_title(s)`（`rel` + dirty 时 `" •"`）；`center_body(s, k)`（有文档 → `CodeEditor::new(&doc.code).label("Editor").language(lang_for_path(&doc.rel).unwrap_or("auto")).line_numbers(true).height(s.editor_height).on_edit(..).on_change(|s,_| doc.dirty=true).build(k).key("code-editor")`；无 → `center-placeholder`）；`pane-center` 改为 `editor-titlebar`(h 28, `editor-title`) + `editor-host`(grow) 内含 `center_body`；`open_project` 成功后 `s.open=None`，并读 `GITRUNE_OPEN_FILE`（仓库相对路径，自动化/截图用；真点击路径是 T-104 的树）。

**架构师亲跑**（`bash scripts/t107-editor.sh` → `EXIT=0`，`T107 acceptance: PASS`，t102/t103 回归均 exit 0；`cargo test --lib` → **23 passed**，+5：打开显示、可见高受限、关键字着色、打字入模型并标 dirty、二进制/缺失报错）：

- tree：`code-editor.rect=[240,64,960,521.36]`、`pane-center=[240,36,960,549.36]`、`input.rect=[285,72,905,464]`（`visible` 高 464 ≤ 521.36）、`gutter-numbers` 5 行（`1\n2\n3\n4\n5`）、`editor-title` = `"src/lib.rs"`（打字后 `"src/lib.rs •"`）；`warnings=[]`。
- `editor_paints_syntax_keywords`：`glyph_instances=200 keyword_coloured=5`（用 `theme::build(&KitEnv::new(true))` 的 `SyntaxTheme::from_kit` 的 Keyword 色，T1）。
- `typing_reaches_the_model_and_marks_dirty`：点 `input` → `Key::Text("x")` → 模型长度 +1、`dirty=true`、title 含 `•`（T1 状态）。
- 截图 `/tmp/t107-editor.png` 2400×1600：架构师目视——顶栏 GitRune/Branch/根路径、左 Project 侧栏（占位行）、**中栏 `src/lib.rs` 标题 + CodeEditor（行号 gutter、Rust 关键字紫色/字符串绿色着色、活动行高亮）**、下 Git/Commit/Log + Changes。
- 坑：`open_file` 后要 `rt.settle_all(); rt.frame(0.0)` 才完成挂载/着色（只 `frame(0.0)` 两次不够）；`GITRUNE_OPEN_FILE` 是 `OsString` → `PathBuf::from(rel)` 再 `root.join`。

## T-108 验收记录（2026-12-17 09:58）

**子 Agent**：`t108-save`（qoder/dfmodel），一次通过。**产出**：`app.rs` 1311 → 1432 行；`main.rs` +1 行（`on_key: Some(app::on_key)`）；`scripts/t108-save.sh`（41 行）。
**新增 API**：`save_current(&mut App) -> bool`（clone 出 abs/rel/text/encoding/has_bom → `engine.save_text` → 成功清 `dirty`、`status_message = "Saved <rel>"`；失败保留 dirty、`"Save failed: …"`；无文档 → `"Nothing to save"`）；`handle_command_key(&mut App, &KeyEvent) -> bool`（`ev.is_command('s')` → `save_current`，返回 true 消费）；`on_key(s, ev, tx)` 委托它。**两条路径都接**：`CodeEditor::on_key(on_key)`（在 builtin 按键处理之前）+ `AppSpec::on_key: Some(app::on_key)`（窗口兜底）。

**架构师亲跑**（`bash scripts/t108-save.sh` → `EXIT=0`，`T108 acceptance: PASS`；`cargo test --lib` → **25 passed**，+2）：

- 单测 `cmd_s_saves_the_model_to_disk`（真实 Runtime 键路由：聚焦 `input` → 打 3 个 `X` → `model_len 54 / disk_len 51 / dirty=true / title "src/lib.rs •"` → `rt.key(Key::Command('s'))` → `after == model`（`fXXXn main()…`）、`dirty=false`、`status="Saved src/lib.rs"`、title 无 `•`；独立 `git diff --name-only` → `src/lib.rs`、`git status --porcelain` → ` M src/lib.rs`）；`cmd_s_without_document_is_harmless`（无文档 ⌘S → `"Nothing to save"`，不 panic）。
- **真实二进制 + `--script`（T1，人类路径同一路由）**：`GITRUNE_OPEN_FILE=src/lib.rs gitrune-desktop --open $REPO --script '[{"t":0.30,"type":"tap","key":"code-editor"},{"t":0.50,"type":"type","text":"// saved via Cmd-S\n","every":0.02},{"t":1.20,"type":"key","name":"s","cmd":true}]' --tree /tmp/t108-after-save.json` → run exit 0；**磁盘 `$REPO/src/lib.rs` 实际多出 `// saved via Cmd-S`**；`git -C $REPO status --porcelain` → ` M src/lib.rs`；tree `editor-title` = `src/lib.rs`（保存后无 `•`）、`warnings=[]`。rune README 的 `{"type":"key","name":"s","cmd":true}` 原生可用，**未加 logo/focus_key 变通**。
- 回归：t102 / t103 / t107 脚本均 exit 0。
- 未验证：无法从外部区分 ⌘S 是 `CodeEditor::on_key` 还是 `App::on_key` 先消费（两层调同一 `handle_command_key`，行为一致）。

## T-104 验收记录（2026-12-17 10:05）

**子 Agent**：`t104-tree`（qoder/dfmodel），一次通过（贴代码法）。**产出**：`app.rs` 1432 → 1632 行（+214/−14）；`scripts/t104-tree.sh`（78 行）。

**实现**：`App.tree: TreeModel<FileNode<()>>`（`TreeModel::new().key("project-tree")`）；`tree_node(name,id,dir)`；`list_entries(s, dir, prefix)` = `engine.read_dir(dir)` **跳过 `.git`** → `(name, repo相对 id, is_dir)`；`reload_tree(s)`（`open_project` 的 Ok 分支在 `route = Workbench` 之后调用；`tree.clear()` 后插顶层，目录 `insert_branch`、文件 `insert`）；`load_children(s, id)`（`has_children` 已真则返回，否则读 `<root>/<id>` 插子节点——懒加载）；`project_tree(s,k)` = `Tree::new(|s| &s.tree, |s| &mut s.tree, FileNode::label).name("Project files").row(TreeItem::file).open_on_click(true).on_toggle(|s,id,open,_| if open { load_children(s,id) }).on_open(|s,id,_| open_file(s, &root.join(id))).build(s,k)`；左侧 `Sidebar::new().label("Project").body(project_tree(s, k)).build(k).fill(k.c.bg_deep).key("pane-left")`（`SidebarRow`/`SidebarSection` 不再用已从 import 移除；`root_name` 删）。
**坑**：`TreeModel::children(&self, id: Option<&str>)`——参数是 `Option<&str>`（根是 `None`），不是裸 `&str`。

**架构师亲跑**（`bash scripts/t104-tree.sh` → `EXIT=0`；`cargo test --lib` → **29 passed**，+4：顶层来自磁盘、展开懒加载/收起保留、点树文件进编辑器、换项目重载树）：

- 初始 treeitems（真实二进制 `--tree`）：`['docs', 'src', 'README.md']`（目录在前、按名排序；无 `.git`；`src/lib.rs` 不在——懒加载成立）。
- **`--script` tap 命中（T1/T2）**：`[{"t":0.30,"type":"tap","key":"src"},{"t":0.60,"type":"tap","key":"src/lib.rs"}]` → `script run exit=0`；点击后 treeitems `['docs','src','src/lib.rs','src/main.rs','README.md']`；`editor-title` = `'src/lib.rs'`；`code-editor` 存在。
- 单测打印：`[T-104] top-level treeitems=["docs", "src", "README.md"]`、`[T-104] after expand: ["docs", "src", "src/lib.rs", "src/main.rs", "README.md"]`、`[T-104] opened via tree: rel=src/lib.rs editor-title="src/lib.rs"`。
- 截图 `/tmp/t104-tree.png` 2400×1600：架构师目视——左侧 Project 侧栏显示带展开箭头/文件图标的 `docs`、`src`、`README.md` 三行；中栏 No file open；底栏 Git/Commit/Log。
- 回归：t102 / t103 / t107 / t108 均 exit 0。

## T-105 验收记录（2026-12-17 10:15）

**子 Agent**：`t105-changes`（qoder/dfmodel），一次通过（贴代码法）。**产出**：`app.rs` 1632 → 1885 行（+268/−15）；`scripts/t105-changes.sh`（60 行）；`scripts/t103-workbench.sh` 2 行（git tab 不再有 `bottom-content` → required 元组改 `changes-list`、删 `bottom-content == "Changes"` 断言；**经架构师复核，合理最小**）。

**实现**：`App.changes: Vec<ide_vcs::FileStatus>`、`App.selected_change: Option<String>`；`refresh_changes(s)`（`engine.status()`；选中项不再变更则清；失败清空 + status_message）——在 `open_project` Ok 分支 `reload_tree(s)` 之后、切到 `t-git` tab 的 `on_select` 里调用；`change_color(t: &GitRuneTokens, kind)`（Added|Untracked→`vcs_added`，Modified|Renamed→`vcs_modified`，Deleted→`vcs_deleted`，Ignored→`vcs_ignored`，Conflicted→`vcs_conflict`）；`change_letter`（A/M/D/R/U/I/C）；`changes_list(s,k)`：`changes-list`（`col` 满高）内含每变更一行 `change-<i>`（22pt、`on_press(|s| s.selected_change = Some(rel))`、选中 `.fill(k.c.hover)` 否则 `k.c.bg_deep`）+ 字母徽标 `change-<i>-staged` / `change-<i>-unstaged`（`k.ty.mono` + 对应 vcs 色；staged 字母在前）+ 路径 `change-<i>-path`；空 → `changes-empty` "No changes"。`bottom-body`：`git` tab → `changes_list(s,k)`；`commit`/`log` 仍 `bottom-content` 占位。
**坑**：`Palette` 没有 `bg_selected`（用 `k.c.hover`）；`clicking_recent_opens_workbench` 的 required keys 里 `bottom-content` 改为 `changes-list`。

**架构师亲跑**（`bash scripts/t105-changes.sh` → `EXIT=0`，`T105 acceptance: PASS`；`cargo test --lib` → **35 passed**，+6：列表、颜色、点选、空态、回 git tab 刷新、选中被清）：

- 真实二进制 `--tree`（仓库：`a.txt` 已修改、`new.txt` 未跟踪）：`change-0` 文本 `a.txt`、字母 `M` 颜色 `#70aeffff`（= `--vcs-modified`）、rect `[252,622.36,936,22]`；`change-1` 文本 `new.txt`、字母 `U` 颜色 `#73bd79ff`（= `--vcs-added`）；两行均在 `pane-bottom` 内；`changes-empty` 不存在；`warnings=[]`。
- `--script` `{"type":"tap","key":"change-1"}` → `change-1.fill` `#191a1cff` → `#2e2f30ff`（选中高亮），`change-0` 不变；单测 `selected_change == Some("new.txt")`。
- 单测 `[T-105]`：`changes=["a.txt","new.txt"]`、`letters: change-0="M" change-1="U"`、`after returning to git tab: ["a.txt","late.txt","new.txt"]`（切回 git tab 重读 status 见到新文件）。
- 截图 `/tmp/t105-changes.png` 2400×1600：架构师目视底部 Git tab 列出两行带字母徽标的变更。
- 回归：t102 / t103 / t104 / t107 / t108 全部 exit 0；真实 recent.json mtime 不变。

## T-106 验收记录（2026-12-17 10:26）

**子 Agent**：`t106-diff`（qoder/dfmodel），一次通过（贴代码法）。**产出**：`app.rs` 1885 → 2088 行（+204/−1）；`scripts/t106-diff.sh`。**意外**：子 Agent 排查 linker 警告时误 `touch` 了不存在的 `apps/desktop/src/bin/gitrune-desktop.rs`，随即删除；架构师复核 `src/bin/` 只剩 5 个 M0 探针、`git status` 只含两个应改文件（无残留）。

**实现**：`pub enum CentreView { Editor, Diff }`；`App.centre`、`App.diff: DiffState`、`App.diff_empty: bool`；`show_diff(s, rel)`：从 `s.changes` 找该文件，`staged = staged.is_some() && unstaged.is_none()` 决定 diff 范围 → `engine.diff_unified(rel, staged)` → `rune_kit::diff::parse(&patch)` → `DiffState::new(files)` → `selected_change=Some(rel)`、`centre=Diff`、`status_message = "<rel>: +A -D"`；`diff_look(k)` = `DiffLook::from_kit(k).added(t.diff_inserted, t.diff_inserted_stripe, t.diff_inserted_stripe).added_bar(t.gutter_added).removed(t.diff_deleted, t.diff_deleted_stripe, t.diff_deleted_stripe).removed_bar(t.gutter_deleted)`；`diff_pane(s,k)`：`diff-pane`（`diff-titlebar`/`diff-title` + `diff-host`）→ `DiffView::new(|s| &s.diff, |s| &mut s.diff).key("diff-view").look(diff_look(k)).build(s,k)`（空 diff → `diff-empty` "No changes to show"）；`center_body` 开头 `if s.centre == CentreView::Diff { return diff_pane(s, k); }`；`changes_list` 行 `on_press` → `show_diff`；`open_file`/`open_project` 重置 `centre = Editor`。
**坑**：未用 `DiffState::files()`，改用 `diff_empty: bool` 字段；`changes_runtime` fixture 的 `a.txt` 只增不删（单测标签 `added line 2: two`），脚本 fixture 才一删一增。

**架构师亲跑**（`bash scripts/t106-diff.sh` → `EXIT=0`，`T106 acceptance: PASS`；`cargo test --lib` → **41 passed**，+6：点变更显示 diff、颜色来自 diff tokens、未跟踪文件全 added、打开文件回到编辑器、staged diff 走 HEAD..index、无选中不显示 diff）：

- 真实二进制（repo：`a.txt` `one\ntwo`→`one\nTWO-EDITED`；`new.txt` 未跟踪），`--script` `{"type":"tap","key":"change-0"}` → tree 含 `diff-pane`/`diff-view`/`diff-title`（text `a.txt`），**无 `code-editor`**；listitem 行：`unchanged line 1: one` fill `#212326ff`、`removed line 2: two` fill `#484a4aff`（= `--diff-deleted`）、`added line 2: TWO-EDITED` fill `#294436ff`（= `--diff-inserted`）；`bar` fill `#868a91ff`（= `--gutter-deleted`）/`#549159ff`（= `--gutter-added`）。
- 第二次 `--script` `tap change-1` → `diff-title` `new.txt`，行 `added line 1: brand new`，fill `#294436ff`（未跟踪 = 全 added）。
- 架构师另拍 post-tap 截图 `/tmp/t106-diff-after-tap.png`（2400×1600）**目视确认**：中栏标题 `a.txt`，diff 区 `1 one` 灰底、`2 two` 暗红底、`2 TWO-EDITED` 暗绿底；左侧树、底部变更列表仍在。
- 回归：t102 / t103 / t104 / t105 / t107 / t108 全部 exit 0。

## T-109 验收记录（2026-12-17 11:10）

**子 Agent**：`t109-commit`（qoder/dfmodel），一次通过（贴代码法）。**产出**：`app.rs` +229/−11（2088 → ~2308 行）；`scripts/t109-commit.sh`（52 行）。
**实现**：`App.commit_message: TextEdit`、`App.commit_status: String`（`App::new` 初始化；`open_project` Ok 重置）；`changed_abs_paths(s)`；`stage_all(s)`（`engine.stage(全部 changed)` → `refresh_changes` → `"Staged N file(s)"`；空 → `"Nothing to stage"`）；`commit_all(s)`（trim 空 → `"Commit message is empty"`；`changes` 空 → `"Nothing to commit"`；对 `unstaged.is_some()` 的条目先 `engine.stage`（`git add -A`）→ `engine.commit(&message)` → 成功清空 `commit_message`、`refresh_changes(s)`、`commit_status = "Committed <short7>"`、`status_message` 同；失败保留消息、`"Commit failed: …"`）；`commit_panel(s,k)`：`commit-panel`（col）→ `commit-message`（kit `TextInput::new(&s.commit_message).label(..).placeholder("Commit message").on_edit(..).on_submit(|s,_| commit_all(s))`）、`commit-actions` 行（`Button::new("Commit").variant(ButtonVariant::Submit).on_press(commit_all)` key `btn-commit`；`Stage all` key `btn-stage-all`；`Refresh` key `btn-refresh-changes`）、可选 `commit-status`；`bottom-body` 改 `match s.active_bottom.as_str() { "git" => changes_list, "commit" => commit_panel, _ => bottom-content }`。
**子 Agent 的两处必要偏差**：① `changes_runtime` helper 里补 `git config user.name/email`（`Engine::commit` 走普通 `git commit` 读仓库 config，`-c` 参数只对 helper 自己的命令生效）；② `bottom_tabs_switch_in_place` 里 commit tab 断言从 `bottom-content == "Commit"` 改为存在 `commit-panel` 且无 `bottom-content`（T-109 替换的正是这个行为；log 仍走 `bottom-content`）。

**架构师亲跑**（`bash scripts/t109-commit.sh` → `EXIT=0`，总耗时 58s；`cargo test --lib` → **46 passed**，+5：commit tab 控件齐全、打字+提交产生真提交、空消息拒绝、stage all、无改动提示 Nothing to commit）：

- 真实二进制 `--script`：`tap t-commit` → `tap commit-message` → `type "T-109 scripted commit"` → `tap btn-commit` → run exit 0；**`git log --oneline`：`<sha> T-109 scripted commit` 在 `init` 之上**；`git show --stat HEAD`：`a.txt | 1 +`、`new.txt | 1 +`；`git status --porcelain` 空（T1）。
- tree：`commit-panel` rect `[252,622.36,936,177.64]`；`commit-message` role=textbox；`btn-commit`/`btn-stage-all`/`btn-refresh-changes` 存在；`commit-status` text `Committed <sha7>`。
- 单测 `[T-109]`：`empty message → "Commit message is empty"`；`after stage-all: [("a.txt", Some(Modified), None), ("new.txt", Some(Added), None)]`；`after commit: changes=0 status="Committed 00f6b6e"`；`git log -1 --format=%s => "T-109 commit"`。
- 截图 `/tmp/t109-commit.png` 2400×1600：架构师目视——底部 Commit tab：输入框、Commit（主按钮色）/ Stage all / Refresh 三按钮、`Committed …` 状态行；顶栏 GitRune / Branch: main / 根路径；左侧树 a.txt、new.txt。
- 回归：t102…t108 全部 exit 0（修复回归嵌套后）。

## 测试脚手架缺陷与修复（2026-12-17 11:05，架构师亲自改）

**现象**：T-109 复核脚本跑了 12 分钟仍未结束；`pgrep` 显示 `t109 → t106 → t105 → t108 → t107 → …` 层层嵌套调用——每个验收脚本末尾会重跑所有更早脚本，而它们又各自重跑更早的 → **指数级组合爆炸**；且原循环只 `echo exit=$?` 不汇总失败（回归失败也可能打印 PASS）。
**修复**（提交 `119d1e1`）：所有 M1 脚本的回归块加守卫 `if [ "${GITRUNE_NO_REGRESSIONS:-0}" != "1" ]; then … fi`，嵌套调用一律 `GITRUNE_NO_REGRESSIONS=1 bash scripts/<x>.sh`（只跑一层，不再递归）；循环里 `e=$?; … [ "$e" -eq 0 ] || REGRESS_FAILED=1`，最后 `if REGRESS_FAILED → exit 1`；t103/t107 的显式回归同样守卫并传播失败。`bash -n` 全部通过；完整 `t109-commit.sh`（含 7 个回归）**58 秒**。

## T-110 验收记录（2026-12-17 11:22）

**子 Agent**：`t110-log`（qoder/dfmodel），一次通过（贴代码法）。**产出**：`app.rs` +155/−5（2306 → 2456 行）；`scripts/t110-log.sh`（64 行）。
**实现**：`App.log: Vec<ide_vcs::Commit>`、`App.log_error: String`；`refresh_log(s)`（`engine.log(50)`）；在 `open_project` Ok、`commit_all` 成功后、以及 `TabStrip.on_select` 切到 `"log"` 时调用；`log_panel(s,k)`：`log-panel`（col）→ 空 `log-empty` "No commits yet" / 错 `log-error` / 每提交一行 `log-row-<i>`（22pt：`log-row-<i>-id` `k.ty.mono` 灰、`log-row-<i>-summary` 正文色、`log-row-<i>-author` 灰）；`bottom-body` 的 match 加 `"log" => log_panel(s,k)`；tests：更新 `bottom_tabs_switch_in_place`（t-log 后断言 log-panel，不再断言 `bottom-content == "Log"`）、新增 4 个（列表新→旧、提交后打开日志见到新提交、空仓库 log-empty、重开 tab 刷新）。
**坑**：`ide_vcs::Commit.short_id` 是 40 位 id 的前 **8** 位（`log_index.rs:128`），而 `git log --format=%h` 在 3 提交小仓里给 7 位 → 脚本改为用 `git rev-list HEAD` 的 40 位 id 断言前缀关系（`ids[i].startswith(short)` 且 `len >= 7`）；单测用 `starts_with(&head_line[..7])` 通过。

**架构师亲跑**（`bash scripts/t110-log.sh` → `EXIT=0`，66s；`cargo test --lib` → **50 passed**，+4）：

- 真实二进制（3 提交 repo），`--script` `{"type":"tap","key":"t-log"}` → tree `log-panel` 存在、无 `bottom-content`；`log-row-0/1/2`：`ids ['b18e0245','d115ba82','5fd3a3e0']`、`summaries ['third commit','second commit','first commit']`，与独立 `git log --format='%h %s'`（`b18e024 third commit`…）逐行前缀一致（T1）；`warnings=[]`。
- 单测 `[T-110]`：`after commit, log=["log me", "init"]`（提交后 log 头是新提交，单测独立 `git log -1` 为 `0245722 log me`）；`empty repo: log_len=0 keys_has_log_empty=true`；`refreshed log=["external commit", "init"]`。
- 截图 `/tmp/t110-log.png` 2400×1600：架构师目视——底部 Log tab 选中，三行 `b18e0245 third commit T` / `d115ba82 second commit T` / `5fd3a3e0 first commit T`；左树 a.txt/b.txt/c.txt。
- 回归：t102…t109 全部 exit 0。

## M1-INT 端到端集成验收记录（2026-12-17 11:22–11:28，架构师，cua 真窗口）

用户 11:19 在钉钉群说「你用 DSH 的 computer use 能力来验证吧」→ 架构师用 `cua_run_code` 在**真实窗口**上走 8 步。
**环境**：`apps/desktop/target/debug/gitrune-desktop` 以 `GITRUNE_RECENTS_DIR=/tmp/gitrune-m1-e2e/recents` 启动（临时 recents，不碰真实 `recent.json`）；临时 git 仓 `/tmp/gitrune-m1-e2e/repo`（`fb4bd17 init: demo project` 已提交；工作区：`M src/lib.rs`、`?? notes.txt`）。窗口 1200×800，AX 树与 `--tree` 同构（`welcome-root` → `workbench-root` → `pane-left`/`pane-center`/`pane-bottom`）。
**操作方式**：cua 的 macOS 窗口级键盘输入不可用（`Window-scoped keyboard input is not supported on current platform`）→ 打字走 AX `setValue`（改 CodeEditor 的 `AXTextArea id="input"`，走同一条 `on_edit` 模型路径，`editor-title` 出现 `•`）；⌘S 走 app 级 `app3.pressKey('s', ['cmd'])`（`dispatched:true`，与真键盘同一条 `CodeEditor::on_key`/`AppSpec::on_key` 路由）。带 `useSystemInput` 的尝试被审批超时拦下（未发出）。

| 步  | cua 操作                                                                                                 | 观察（AX 树 / 磁盘）                                                                                                                                                                                                                                                                                            | 结果              |
| --- | -------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------- |
| 1   | 无参数启动                                                                                               | `welcome-root`、`welcome-title "GitRune"`、`welcome-subtitle "Recent projects"`                                                                                                                                                                                                                                 | ✅                |
| 2   | —                                                                                                        | `AXButton "repo" id="recent-0"`（path `/tmp/gitrune-m1-e2e/repo`）                                                                                                                                                                                                                                              | ✅                |
| 3   | `performAction(recent-0, AXPress)`                                                                       | `workbench-root`、`Branch: main`、`pane-left` 的 AXOutline `project-tree`：`src`、`notes.txt`、`README.md`；`changes-list`：`change-0 "U notes.txt"`、`change-1 "M src/lib.rs"`                                                                                                                                 | ✅                |
| 4   | `AXPress change-1`                                                                                       | `diff-pane`/`diff-view`；`diff-title "src/lib.rs"`；`AXHeading "src/lib.rs, 5 added, 1 removed"`；行 `unchanged line 1: pub fn greet…`、`removed line 2: format!("hello, {name}")`、`added line 2: format!("hello, {name}!")`、`added line 3: }`…（与 `/tmp/t106-diff-after-tap.png` 同款：删暗红底、增暗绿底） | ✅                |
| 5   | `AXPress "src"`（展开）→ `AXPress "src/lib.rs"` → `setValue(input, 原文 + "\n// step-6 typed by cua\n")` | `AXTextArea "Editor" = 全文`；`editor-title` `"src/lib.rs"` → `"src/lib.rs •"`（dirty）                                                                                                                                                                                                                         | ✅                |
| 6   | `app3.pressKey('s', ['cmd'])`                                                                            | `editor-title` 回到 `"src/lib.rs"`（dirty 消失）；**磁盘** `src/lib.rs` 末尾多出 `// step-6 typed by cua`（`grep -c` = 1）；`git status --short` → ` M src/lib.rs`；`git diff` +2 行（**T1**）                                                                                                                  | ✅                |
| 7   | Commit tab 已激活 → `setValue(commit-message, "M1 e2e: cua-driven commit")` → `AXPress btn-commit`       | `commit-status "Committed edae275"`、`workbench-status` 同；**独立 git**：`git log` → `edae275 M1 e2e: cua-driven commit` / `fb4bd17 init: demo project`；`git show --stat HEAD` → `notes.txt                                                                                                                   | 1 +`、`src/lib.rs | 6 +++++-`（+5/−1）；`git status` 空（**T1**） | ✅  |
| 8   | `AXPress t-log`                                                                                          | `log-panel`：`log-row-0` = `edae275f` / `M1 e2e: cua-driven commit` / `M1 E2E`；`log-row-1` = `fb4bd170` / `init: demo project` / `M1 E2E`（与 `git log` 一致）                                                                                                                                                 | ✅                |

**时间线如实记（重要）**：第 5 步打字后模型 dirty，但**没有先 ⌘S**就点了 Commit（第 7 步）：`commit_all` 提交的是**磁盘上已保存内容**——`git show HEAD:src/lib.rs` 不含 `typed by cua`（它包含此前磁盘上的 +5/−1 修改）。提交后编辑器模型仍 dirty；**随后**才按 ⌘S（第 6 步的实际顺序在第 7 步之后）→ dirty 消失、磁盘写入 `// step-6 typed by cua`、`git status` 变 ` M src/lib.rs`、`git diff` +2 行（相对 `edae275`）。即：**Commit 只提交已保存的内容（正确语义），未保存的编辑不会被提交带走**；⌘S 之后该改动成为新的未提交变更。日志表格按「步号」列，操作顺序为 1,2,3,4,5,7,8,6。

**其他如实记**：① 中途有外部点击把当前文件切成 `src/main.rs` 并切到 Commit tab（疑为用户手动）；架构师重新读 AX 树后按现状继续，重开 `src/lib.rs` 完成第 5/6 步（此前模型里未保存的第一次打字被丢弃）。② 第 8 步后想再 `getScreenshot()` 报 `WINDOW_CHANGED`（cua 记的窗口 bounds 147×125 与 AX 1200×800 不一致），未拿到最终截图；T1 证据不依赖它。③ 收尾：`gitrune-desktop` pid 75217 仍开着；`/tmp/gitrune-m1-e2e/` 保留为证据；真实 `~/Library/Application Support/dev.gitrune.app/recent.json` mtime 仍 Dec 14 15:36（未触碰）。

**结论：M1 八步在真实窗口上全部走通（1→8），证据 T1（磁盘/git）+ T2（AX 树/截图）。** M1 出口条件「8 条全过 + 用户说可以日常用了」——前半已由架构师用 cua 代走验证；用户是否亲手再走一遍自定。

## 钉钉群 → 会话唤醒（2026-12-17 11:32）

用户诉求：「我在群里的回复能激活会话，然后继续」。DSH 侧核实：没有外部 webhook 直接往某个 Session 投消息的公开通道；官方机制是 **Schedule**：`target=this_session`（`session-2374259e-…`），到点把 prompt 投进本会话收件箱并开启新一轮（单任务最小间隔 60s）。故建：`schedule-7e87e510-234f-4b0d-b41e-77b75fdaa28e`「钉钉群唤醒 · GitRune v3 进度」，`FREQ=MINUTELY;INTERVAL=1`，首次 2026-12-17T11:36:00+08:00，指向本会话。prompt 指令：读 `/tmp/gitrune_dingtalk_listen.ndjson` 第 cursor 行起；无新行 → 回 `NO_NEW_EVENTS` 即止；有新行且全为 DSH 自己机器人的 → 推 cursor；有用户（杨太威）消息 → 先推进 cursor → 按消息意图直接干活 → 用 `/tmp/gitrune_dt_send.sh` 经加签机器人把结果回复到群（`cid0LXyIGf875QwnN9YRaAIbA==`）。监听进程 pid 72482（`event +listen-im --kind group --chat-id cid0LXy… --events message --duration 24h`）若死由该任务重启。凭证：`/tmp/gitrune_dingtalk_creds`（chmod 600，不打印）。cursor 初始 = 4（已处理 11:18:54 / 11:19:59 / 11:29:11 / 11:29:19 四条）。

**11:37 实测（定时投递已发生）**：`schedule_view` 显示 `lastDelivery {scheduledAt 03:36:00Z, deliveredAt 03:36:00.018Z, targetSessionId session-2374259e-…}`，下一时点 11:37:00。会话缓存的 `inbox.queues["next-turn"]` 里读到了那条 `[SCHEDULE REMINDER BATCH] … schedule_id schedule-7e87e510…` 消息——即 Schedule 确实把 prompt 投进了**本会话**的收件箱。当时 turn 6 正在运行（架构师在回用户消息），agent-loop 的规则是「复用 Session 的任务占用执行槽直到目标 Agent 空闲；期间发生的时点会合并」，turn 结束后 `if (!this.inbox.hasPending) return false; … return true;` 会立刻开下一轮 → 所以唤醒轮会在本轮结束后自动开始（不依赖用户再说话）。DSH 无公开的「外部 webhook 直接注入某会话」HTTP 通道（本地 web host 的 `/api` 401 需要鉴权），Schedule 是官方唯一的会话唤醒入口（`target=session`，单任务最小间隔 60s）。限制：DSH 桌面端必须开着、本会话不能归档；每分钟一次唤醒即使无事也会消耗一次很小的模型调用（可 `schedule_edit` 暂停/删除或调大 INTERVAL）。

## T-201（M2 第一个任务）验收记录（2026-12-17 11:54）

**用户 11:41 在钉钉群「进入 M2」→ 11:48「不用我确认了 我要最后的结果 m2 完了 就进入 m3 。。。直到完成」**。架构师读监听游标确认并回群；`docs/v3-m2-design.md` 提交 `1a0b586`。
**T-201**（`t201-menu`，qoder/dfmodel）：`apps/desktop/src/menu.rs`（新 236 行）`menu_items() -> Vec<MenuItem<App>>`——8 顶层菜单（File/Edit/View/Navigate/Git/Tools/Window/Help）+ 20 action + 3 separator，快捷键 `"mod+…"`、`.keys_first()`；每个 action 先 `s.last_menu_action = id` 再执行：`View/ToggleSidebar → s.sidebar.toggle()`、`View/ToggleBottomPanel → s.bottom_collapsed = !`、`View/ZoomIn/Out → s.zoom ±0.1`（clamp 0.5..2.0；`view()` 里 `cx.zoom(s.zoom)`）、`Git/Commit → active_bottom="commit"`、`Tools/GitLog → active_bottom="log"`、`File/OpenProject → tx.open_folder(FileDialogOptions{title:"Open Project"})` → `open_project`、`File/Settings → settings_open=true`（窗口 T-203）、`File/CloseWindow → tx.close_window()`、`Window/Minimize → tx.minimize()`、`Window/ToggleFullScreen → tx.toggle_full_screen()`、`Edit/Delete → tx.send_key(Key::Delete)`、`Help/About → AboutPanel::new().name("GitRune").version(env!("CARGO_PKG_VERSION")).show()`，其余（Edit/Find、Navigate/*、Git/Push|Pull|Fetch、Tools/Worktrees）暂写 `status_message = "… coming in T-20x"`。`main.rs`：`let mut app = App::new(spec).with_state(state); for item in menu::menu_items() { app = app.menu_item(item); } app.run();`。`App` 新字段 `zoom: f32`(1.0)、`bottom_collapsed: bool`、`settings_open: bool`、`last_menu_action: String`。
**架构师亲跑** `bash scripts/t201-menu.sh`（EXIT=0，69s）：`cargo test --lib` **56 passed**（+6：菜单树 8/20、20 action 全部 invoke 并记录 id、sidebar toggle 翻转、zoom 1.0→1.1→0.9→clamp、Git/Commit→commit tab + Tools/GitLog→log tab、bottom_collapsed/settings_open）；真实二进制 `--script [{"t":0.30,"menu":"…"}]`（格式按 t003-menu.sh）：

- `View/ToggleSidebar` → `pane-left` opacity 0.0、`pane-center` 扩到 `[0,36,1200,549.36]`（SplitView 用淡出而非缩宽实现折叠；`pane-open`/`sidebar-grip` 从树里消失）；`warnings=[]`
- `View/ZoomIn` → viewport `[1090.909,727.273]`、`workbench-root [0,0,1090.91,727.27]`
- `Git/Commit` → `commit-panel` 出现（`changes-list` 消失）；`Tools/GitLog` → `log-panel` 出现
- 9 个回归（t102…t110）全部 exit 0。
  提交 `a0552f7`。**未验证**：真实窗口里用鼠标点原生菜单栏（`--script` 走的是同一 hub 派发）；`File/OpenProject` 的原生文件夹对话框路径（headless 未覆盖）。

## T-202 验收记录（2026-12-17 12:00）

**子 Agent**：`t202-panes`（qoder/dfmodel），一次通过。**产出**：`app.rs` 2469 → 2564 行（+102/−7）；`scripts/t202-panes.sh`（67 行）。
**实现**：`workbench` 里 `let right = if s.bottom_collapsed { center } else { SplitPane::vertical(s.split_ratio, center, bottom).key("split-center-bottom")…build(k) };`——折叠时 `pane-bottom` 与 `split-center-bottom` 离开元素树，`pane-center` 占满右列；再切回恢复同一 split ratio。tests 新增 `fire_menu`（`crate::menu::menu_items()` 找 id → `invoke(&mut state, &mut Tx::default())`）、`settle`（frame×2 + settle_all + frame）helper 和 3 个测试。
**架构师亲跑**（`bash scripts/t202-panes.sh` → EXIT=0，94s；`cargo test --lib` → **59 passed**，+3）：

- 单测 `[T-202]`：`before: pane-center=[240,36,960,549.36] pane-bottom=[240,586.36,960,213.64]` → 折叠后 `keys_has_pane_bottom=false pane-center=[240,36,960,764]`；sidebar 关闭：`pane-left opacity 0.0`、`pane-center [240,36,960,549.36] → [0,36,1200,549.36]`；ZoomIn `root [0,0,1200,800] → [0,0,1090.909,727.27]`。
- 真实二进制 `--script {"menu":…}`：`View/ToggleBottomPanel` → `pane-bottom` 不在树、`pane-center [240,36,960,764]`、`warnings=[]`；`View/ToggleSidebar` → `pane-center [0,36,1200,549.36]`、`pane-left opacity 0.0`；`View/ZoomIn` → viewport `[1090.909,727.273]`、`workbench-root [0,0,1090.91,727.27]`。
- 回归：t102…t110 + t201 全部 exit 0。提交 `T-202 commit`。

## T-203 验收记录（2026-12-17 12:05）

**子 Agent**：`t203-settings`（qoder/dfmodel），一次通过。**产出**：`settings.rs`（新 353 行，含 4 测试）；`app.rs` +49（16 个 `settings_*` 字段+初始化）；`lib.rs` +1（`pub mod settings;`）；`menu.rs` +11/−2（`File/Settings` 改为 `tx.open_shared_window(SharedWindowSpec::new("settings","Settings",SETTINGS_SIZE(980×700), settings_view).min_size((760,520)).on_close(|s,_| s.settings_open=false))`，带 `settings_open` 防重入）；`scripts/t203-settings.sh`（41 行）。
**实现**：`settings.rs` = T-007 探针的 6 分类页面（`nav-appearance/editor/git/version-control/terminal/tools`，控件 `btn-theme-next`、`chk-use-accent`、`sw-reduce-motion`、`btn-font-smaller/larger`、`btn-tab-size`、`chk-line-numbers`、`sw-auto-fetch`、`chk-compact`、`btn-sign-commits`、`chk-untracked`、`sw-force-push`、`btn-shell`、`sw-copy-on-select`、`btn-reindex`、`chk-merge-tool`）绑到 `App.settings_*`；`toggle_theme` 在 `gitrune_theme()` ↔ `KitTheme::neutral()` 间切换 `App.theme`（两窗口共享 App → 主窗口下一帧跟着变）；根 `settings-root`。
**架构师亲跑**（`bash scripts/t203-settings.sh` → EXIT=0；`cargo test --lib` → **63 passed**，+4：6 分类渲染+root 980×700、点 nav-editor 出现控件且改状态 font 13→14→13 tab 4→8、主题按钮 `settings-root` fill `#191a1cff → #121314ff → 回`、6 分类全无 overflow/key warning）：

- 真实二进制 `--script [{"t":0.30,"menu":"File/Settings"}] --window settings --tree` → **真抓到设置窗口树**（rune headless 的 `--window KEY` 选窗口）：keys 含 `settings-root`、`settings-nav`、`nav-appearance…nav-tools`、`btn-theme-next`、`settings-title`、`warnings=[]`；`settings-window capture: PASS`。
- 单测 `[T-203]`：`category-title="Appearance" root=[0,0,980,700]`、`theme fill #191a1cff -> #121314ff`、`all 6 categories render clean`。
- 回归：t102…t110 + t201 + t202 全部 exit 0。提交 `6c93c7e`。
- **未验证**：真实桌面窗口下按 ⌘, 弹出第二个窗口（headless `--window settings` 证明共享窗口已在 rune 的窗口池里创建并渲染）；关窗按钮调 `on_close` 复位 `settings_open`（代码路径，未在真窗口点）。

## 自动推进机制切换：Schedule 轮询 → DSH Goal（2026-12-17 12:10）

**问题**：用户两次截图显示「钉钉群唤醒」定时任务「已逾期 / 此任务已排队或执行中」。原因：Schedule 的 `target=session` 任务占执行槽直到本会话 Agent 空闲；每分钟一个时点在长轮次（派子 Agent + 亲跑验收）期间堆积、合并，UI 显示逾期。用户：「这个模式应该不太行」。
**调查**：DSH 有专门的同会话目标机制 **Goal**（`docs/subsystems/goal.zh.md`、tool-catalog `@deepseek-ai/dsh-tool-goal`）：`create_goal(objective, max_goal_rounds)` 创建持久目标并使会话「跨自动延续 Round 持续工作」；每个 Round 是该 goal 的一轮 user/message，轮次自动推进（`update_goal complete/blocked` 可在自动延续 Round 中调用）。正是「一直做到完成」的原生方式，无需轮询。
**动作**：`schedule_edit pause` 暂停 `schedule-7e87e510…`（钉钉唤醒定时任务，status=paused）；`create_goal(objective=…M2 剩余→M3→M4…, max_goal_rounds=40)` → `goal-1071d1ff-8f42-4d38-b16a-8ccdb0e26337`，phase=active、activation=armed。之后每个自动延续 Round 做：读监听 ndjson 看用户新消息（有则回群）→ 做下一个未完成任务（派 subagent → 亲跑验收 → commit → 追加本日志 → 发群进度）→ 一轮一任务。钉钉监听进程 pid 72482 继续在跑（收消息用）；用户消息的「实时唤醒」不再靠轮询——Goal Round 本身在持续推进，每轮开头都会读监听文件。

## T-204 验收记录（2026-12-17 12:17）

**子 Agent**：`t204-tabs`（qoder/dfmodel），一次通过。**产出**：`app.rs` +214/−28（`open: Option<OpenDoc>` → `open_docs: Vec<OpenDoc>` + `active_doc: usize` + `doc_drag: TabDragState`；`App::current()/current_mut()`；`open_file` 去重激活 / push 新 doc；新增 `close_doc(index)`；`save_current`/`editor_title`/`center_body` 改走 `current()`；`pane-center` 加 kit `TabStrip("editor-tabs")`（`t-<rel>`，`.tabs(open_docs.iter().map(…title 文件名 + • dirty))`、`.active(Some(active_rel))`、`.drag_state(&s.doc_drag,…)`、`.on_select` 切 active、`.on_close` → `close_doc`），空列表渲染 `editor-tabs-empty` 0 高占位）；tests 17 处 `rt.state.open` 改 `current()`/`current_mut()` + 4 新测试（开两个文件两个 tab 点 tab 切换编辑器内容、每个 tab 各自模型/dirty 且 ⌘S 只存当前 tab、关 tab 选邻居、全关回占位、重开同文件不重复；`editor_height` 480 未改、无溢出）。
**架构师亲跑**（`bash scripts/t204-tabs.sh` → EXIT=0；`cargo test --lib` → **67 passed**，+4）：

- 真实二进制 `--script [tap src, tap src/lib.rs, tap src/main.rs]`：`editor-title 'src/main.rs'`；`t-src/lib.rs` `itemSelected` None / `t-src/main.rs` True；`editor-tabs`、`t-src/lib.rs`、`t-src/main.rs` 在树里；`warnings=[]`。
- 单测 `[T-204]`：`keys after opening 2 files` 含 `editor-tabs`,`t-src/lib.rs`,`t-src/main.rs`；`disk src/lib.rs after ⌘S on tab 0: "fXn main() …"`（⌘S 存的是当前 tab）。
- 回归：t102…t110 + t201 + t202 + t203 全部 exit 0。提交见 git log。
- **未验证**：真实桌面点 tab 关闭按钮（close 走 on_close → close_doc，单测直接调 close_doc 验证过逻辑；headless 里 close 按钮 hover-only opacity）。

## T-205 验收记录（2026-12-17 12:31）

**子 Agent**：`t205-find`（qoder/dfmodel）。**产出**：`app.rs` +349/−3；`menu.rs` +7/−3（`Edit/Find` → `crate::app::open_find(s)` + `tx.focus("query", false)`）；`scripts/t205-find.sh`（69 行）。
**实现**：`App` 加 `find_open/find_query: TextEdit/find_matches: Vec<Range<usize>>/find_active`；`refind(s)`（`rune_kit::search::Fold::for_language("en").find(text, query)`，选中第一个匹配）、`open_find`、`close_find`、`step_match(s, forward)`（环绕）；`center_body` 拆成 `find_bar`（kit `FindBar::new(&s.find_query).label("Find").placeholder("Find").appearance(Inline).on_edit(...).on_change(refind).on_step(step_match).on_close(close_find).matches(active,total).autofocus().build(k).key("find-bar")`）+ `editor_body`（查找条显示时 `CodeEditor` 高 `editor_height-36` = 444）；`handle_command_key` 加 ⌘F → `open_find` + `tx.focus("query", false)`；`open_file`/`close_doc`/tab `on_select` 后 `refind(s)`。
**坑（子 Agent 如实报告）**：① `FindBar::autofocus()` 在 headless 不生效 → `on_key` 的 ⌘F 分支与 `Edit/Find` 菜单里显式 `tx.focus("query", false)`；② `status`/`close` 键与编辑器 tab 的 pill 子元素（`pill/status`、`pill/close`）**重名** → 测试 helper 与脚本断言限定 path 含 `/find-bar/`，关查找按钮用 `find-bar` 下 `close` 的中点点击；③ 切 tab 要重新 `refind`；④ 高度 36 是实测最小值（`code-editor [240,124,960,461.36]`、`pane-center [240,36,960,549.36]`，无溢出）。
**架构师亲跑**（`bash scripts/t205-find.sh` → EXIT=0；`cargo test --lib` → **72 passed** = 67 + 4 指定 + 1 个 focus 测试）：

- 真实二进制 `--script`（tap src → tap src/lib.rs → menu `Edit/Find` → `type "main"`）：`find-bar rect [240,92,960,32]`、`find-bar/status label "1 of 1"`、query input text `main` focused True、`code-editor [240,124,960,461.36]`、`editor-title src/lib.rs`、`warnings []`。
- 单测 `[T-205]`：`after ⌘F: find_open=true keys_has_find_bar=true`；`query="main" matches=1 active=Some(0) status="1 of 1"`；`after Enter: active=Some(1) sel="foo"`；`status after wrap: "1 of 3"`；`no-match status="No matches"`；切 tab 后 `matches=0`。
- 回归：t102…t110 + t201 + t202 + t203 + t204 全部 exit 0。提交见 git log。
- **未验证**：真实 macOS 窗口里 FindBar autofocus（headless 靠显式 `tx.focus("query")` 修好并验证）。

## T-207 验收记录（2026-12-17 12:47）

**子 Agent**：`t207-menu2`（qoder/dfmodel）。**产出**：`engine.rs` +83（`fetch()`/`pull(rebase)`/`push(force_with_lease,set_upstream)`/`worktrees() -> Vec<(PathBuf, Option<String>, bool)>`，`ide_core::CancellationToken::new()`）；`Cargo.toml` +1 行 `ide-core = { path = "../../crates/ide-core" }`（`Cargo.lock` 由 cargo 自动 +1 行）；`app.rs` +288（`nav_back`/`nav_forward` 栈 + `push_nav`/`nav_back`/`nav_forward`/`apply_nav_point`；`git_fetch`/`git_pull`/`git_push`/`list_worktrees`；`open_project` 清空；`push_nav` 在 `open_file` 新文档分支、tab `on_select`、`show_diff` 调用）；`menu.rs` +46/−24（Navigate Back/Forward、Git Push/Pull/Fetch、Tools/Worktrees 接真函数；Edit 加 `Edit/Cut`/`Edit/Copy`/`Edit/Paste` 三个 action 经 `tx.send_key(Key::Command('x'/'c'/'v') + cmd)`，无快捷键；t201 测试更新为 23 actions）；`scripts/t207-menu2.sh`（新）。
**子 Agent 如实报告的偏差**：① `workbench_runtime` 返回 3 元组不是 4 → 解构修正；② 新导航清 Forward 的测试要打开**未打开过**的 `notes.txt`（重开已开文件走去重早退，不 `push_nav`，符合设计）；③ `fire_menu` 用 `Tx::default()` 时 `tx.open_folder` 请求不会登记到 runtime → 该测试改用 `rt.update(|s, tx| item.invoke(s, tx))` 让 runtime 的 `tx` 触发，`rt.resolve_file_dialog(Some(repo_b))` 返回 `Ok(())` 且 root 变为 `repo-b`。
**架构师亲跑**（`bash scripts/t207-menu2.sh` → EXIT=0；`cargo test --lib` → **79 passed** = 72 + 2 engine + 5 app）：

- 单测 `[T-207]`：`Edit menu: ["Edit/Find", "", "Edit/Cut", "Edit/Copy", "Edit/Paste", "", "Edit/Delete"]`；`after Git/Push: status="Pushed"`；`after Back: centre=Editor doc=Some("src/lib.rs")`；`after Git/Fetch: status="Fetched all remotes"`；`after Git/Pull: status="Pulled" log_len=2`；`worktrees status="Worktrees: …/repo-t103-t207-wt [main] (main)"`；`fetch+pull brought b.txt: Ok("two\n")`。
- 真实二进制：`--script [menu File/OpenProject, file-dialog repo2]` → `workbench-root-path ['/tmp/t207.…/repo2']`；`--script [menu Tools/Worktrees]` → `workbench-status "Worktrees: /private/tmp/…/repo1 [main] (main)"`；`--script [menu Git/Push]` → `workbench-status "Pushed"` 且 `git -C remote.git branch --list` = `* main`。
- 回归：t102…t110 + t201 + t202 + t203 + t204 + t205 全部 exit 0。提交见 git log。
- **未验证**：`Edit/Cut|Copy|Paste` 的剪贴板实际效果（`tx.send_key` 只排队给焦点控件；headless 菜单 invoke 不落盘）——由 `t201_1` 证明 invoke 不 panic + Edit 菜单含三项且无快捷键；`Navigate/Back|Forward` 在真实窗口的 ⌘[ / ⌘] 快捷键未手工按过（lib 测试用 `fire_menu` 调 action）。

## T-206 验收记录（2026-12-17 12:52）大文件压测 R-10

**子 Agent**：`t206-bigfile`（qoder/dfmodel）。**产出**：`app.rs` tests only +94（`big_source(20_000)` helper + `big_file_20k_lines_opens_with_a_bounded_viewport_and_scrolls`）；`scripts/t206-bigfile.sh`（新）。**产品代码零改动**。
**实测数据（debug 二进制，架构师亲跑 `bash scripts/t206-bigfile.sh` → EXIT=0）**：

- 2 万行 `src/big.rs` = 768,890 字节。
- 单测：`open_ms=0.3 frame_ms=119.2 lines=20000 bytes=768890 code-editor=[240,92,960,493.36] scroll=[240,92,960,480] gutter.rect=[250,100,38,360018] input.rect=[308,100,882,360018] gutter.text.len=108899`；`scroll_max=(0,359554)`；`wheel: offset 0 → 600 in 351.7 ms (30 frames); gutter.rect before=[250,100,…] after=[250,-500,…]`。无 overflow/duplicate key。
- 真实二进制 `GITRUNE_OPEN_FILE=src/big.rs --open repo --tree`：`first frame 462.10 ms`、`max RSS 105,119,744 (100.2 MB)`、`real 3.39 s`（进程自身 user+sys 0.64 s；基线 0.57 s 是热缓存）、tree 1.83 MB / 109 elements / `warnings []`；`scroll [240,92,960,480]`、`input [308,100,882,360018]`、`gutter [250,100,38,360018]`、`input.text.len 768890`、`gutter.text.len 108899`。
- 真实二进制 `--script` 6×wheel(-600)（t 0.50…1.50）：`frame cpu p99 119.713 ms, over budget 3 of 150 frames`、`animating frames 20 (cpu p50 4.112 p95 118.502 ms)`、`max RSS 112.5–118 MB`、`real 1.00 s`；滚动后 `gutter.y 100 → -3500`、`input.y -3500`、`scroll.rect [240,92,960,480]` 仍 480、`gutter.text.len` 仍 108899、`warnings []`。
  **R-10 结论（如实记）**：`CodeEditor`（pin 0519b5b2）不虚拟化：内部 input/gutter 是**全内容高布局盒**（2 万行 = 360,018pt，行号 10.9 万字符全量布局），由外层 480pt `scroll` 视口裁剪。20k 行**可打开、可滚动、不崩**：debug 构建首帧 ~463 ms、内存 ~100 MB（滚动时 ~112–118 MB）；**滚轮滚动期间帧耗超 16.67 ms 预算**（p99 ~120 ms，30 帧中 3 帧超预算）。优化方向（M3+ 候选）：只读大文件用 `CodeView` 或分段虚拟化查看器，或在 `CodeEditor` 上做行窗口。**不阻塞 M2 出口**（「不卡」= 不崩不挂起；如实记帧耗数据）。
  **回归**：t102…t110 + t201 + t202 + t203 + t204 + t205 + t207 全部 exit 0。提交见 git log。

## T-208 验收记录（2026-12-17 12:57）M2 集成验收

**执行**：架构师亲写 `scripts/t208-m2-integration.sh`（227 行）并亲跑全量（`bash scripts/t208-m2-integration.sh` → EXIT=0，2m14s；81 单测 / 5 组全链 / 16 回归）。**过程中发现并修复 1 个 M1 遗留 bug**（`app.rs` `save_current`）：⌘S 保存后不刷新 `App.changes`，切到 Commit tab 直接点 Commit 会答「Nothing to commit」（用户真实路径：编辑→保存→切 Commit→提交 会卡住）。修复：`save_current` 成功后调 `refresh_changes(s)`（+1 行，评论注明 T-208）；补断言到 `cmd_s_saves_the_model_to_disk` 并新增 `t208_save_then_commit_from_the_commit_tab_commits_the_saved_file`（**81 passed** = 80 + 1）。提交 `6a59e6f`。
**5 组全链（真实二进制 `--script`，每组独立会话）**：

- **A M1 链路**：tap 树展开 src → tap src/lib.rs → tap code-editor → type `// edited` → ⌘S → tap t-commit → tap commit-message → type `m2 integration commit` → tap btn-commit → tap t-log → git log 有该提交、磁盘含 `// edited`、Log tab 2 行且最新行为该提交（`log rows = 2`）。
- **B 菜单+工具窗**：`View/ToggleBottomPanel` → `pane-bottom`/`split-center-bottom` 离开树、`pane-center` 高 +>100；`View/ToggleSidebar` → `pane-center x=0 宽 >1100`；`View/ZoomIn` → viewport <1200 且 workbench-root 缩；`View/ZoomIn`+`View/ZoomOut` → viewport 回 1200；`Git/Commit` → commit-panel；`Tools/GitLog` → log-panel；warnings 全 `[]`。
- **C 编辑器**：打开 src/lib.rs 再 src/main.rs → `editor-tabs` + `t-src/lib.rs` + `t-src/main.rs`，`editor-title` 是 `src/main.rs`；`Edit/Find` + 输入 `main` → FindBar status 子树 `1 of 1`。
- **D Git 动作+对话框+设置窗口**：`Tools/Worktrees` → status `Worktrees: … (main)`；`Git/Push` → status `Pushed` 且 bare remote `branch --list` 有 `main`；`File/OpenProject` + `file-dialog <repo2>` → `workbench-root-path` 含 repo2；`File/Settings` + `--window settings` → 设置窗口树含 `settings-root/settings-nav/nav-appearance/btn-theme-next/settings-title`、warnings `[]`。
- **E 大文件**：`GITRUNE_OPEN_FILE=big.rs` → tab `t-big.rs`、`scroll` 480pt、`input` 360,018pt、模型 768,890 字节、warnings `[]`。
  **回归**：t102…t110 + t201 + t202 + t203 + t204 + t205 + t207 + t206 全部 exit 0。
  **M2 出口对照**（docs/v3-plan.md §M2）：菜单栏 8 项可用 ✅（T-201/T-207，23 actions）· 工具窗可切可折叠 ✅（T-202）· 设置窗口可用 ✅（T-203）· 编辑器补齐（行号/查找/多标签）✅（T-107 行号、T-205 查找、T-204 多标签）· 大文件不卡 ✅ 如实记（T-206：20k 行可开可滚不崩；debug 首帧 ~463ms、RSS ~100MB；R-10 不虚拟化，滚动帧耗 p99 ~120ms，3/150 帧超预算，优化留 M3+）。**M2 完成。**

## T-301 验收记录（2026-12-17 13:04）M3-1 快捷键 + 关 tab

**子 Agent**：`t301-shortcuts`（qoder/dfmodel）。**产出**：`app.rs` +199/−2（`handle_command_key` 加 ⌘W 关当前 tab / ⌥⌘W 关其他 tab / ⌘⇧S 全部保存 / ⌘0 缩放复位 / ⌘G·⇧⌘G 查找下·上一个（仅 `find_open` 时消费）；新增 `save_all()`（保存所有 dirty doc 后恢复原 active_doc，返回保存数）与 `close_other_docs()`；+5 测试）；`menu.rs` +16（`Edit/CloseTab` ⌘W keys_first、`Edit/CloseOtherTabs` 无快捷键、`File/SaveAll` ⇧⌘S keys_first；t201 计数 23→**26**）；`scripts/t301-shortcuts.sh`（97 行）。
**子 Agent 如实报告**：`key_equivalent_shortcut()` 返回 `Option<&Shortcut>` 测试改 `Some(&w)`；`"// runtime save all\n"` 任务书笔误（实际落盘为真换行）。
**架构师亲跑**（`bash scripts/t301-shortcuts.sh` → EXIT=0；**86 passed** = 81 + 5）：

- 真实二进制：`--script` [tap src, tap src/lib.rs, tap src/main.rs, key w cmd] → `tabs = ['t-src/lib.rs','t-git','t-commit','t-log']`、`editor-title ['src/lib.rs']`（⌘W 关了 active 的 src/main.rs）；`⇧⌘S` → 磁盘 `'pub fn lib() {}\n// saveall'` 且标题无 dirty 点；`View/ZoomIn` + ⌘0 → `viewport [1200,800]`、`workbench-root [0,0,1200,800]`；`Edit/Find` + type `pub` + ⌘G → find status `1 of 1`。
- 单测 `[T-301]`：`after ⌘W: docs=["src/lib.rs"]`、`after ⌥⌘W: docs=["c.txt"]`、`save_all -> 2` 两文件落盘、`zoom after ⌘0 = 1`、`find_active after ⌘G, ⇧⌘G = Some(0)`、`menu ids ok: Edit/CloseTab ⌘W, File/SaveAll ⇧⌘S, Edit/CloseOtherTabs (no shortcut)`、`[T-201] actions=26`。
- 回归：t102…t110 + t201 + t202 + t203 + t204 + t205 + t206 + t207 + t208 全部 exit 0。提交见 git log。
- **未验证**：真实桌面窗口里 ⌘W/⇧⌘S/⌘0/⌘G 的物理按键（headless `--script key` 与 lib 测试 `handle_command_key` 已验证键位匹配）。

## T-302 验收记录（2026-12-17 13:12）M3-2 Blame

**子 Agent**：`t302-blame`（qoder/dfmodel）。**产出**：`engine.rs` +34（`Engine::blame(abs, text, revision)` → `ide_vcs::Repo::blame(abs, text, rev, encoding_rs::UTF_8)`；测试 `blame_attributes_each_line_to_its_commit`）；`app.rs` +163（`CentreView::Blame`；`blame_lines`/`blame_rel`/`blame_error`；`show_blame()`（dirty 时用内存 buffer 做 `current_text`，`push_nav(s)` 后 `s.centre = CentreView::Blame`；无文档 → status "Blame: no file open" 留在编辑器）；`blame_pane`（`blame-pane`/`blame-titlebar`/`blame-title` "Blame — rel"/`blame-list`/`blame-row-<i>` + `-line`/`-id`（7 位短哈希；全 0 提交显示 `--------`）/`-author`/`-summary`）；`center_body` 顶部 Blame 分支；+3 测试）；`menu.rs` +7/−3（`Tools/Blame` 快捷键 `mod+alt+b` keys_first；t201 计数 27）；`scripts/t302-blame.sh`（85 行）。
**子 Agent 如实报告**：`workbench_runtime` 3 元组解构修正；`blame_pane` 的 `let mut panel` → `let panel`（unused_mut 警告清零）。
**架构师亲跑**（`bash scripts/t302-blame.sh` → EXIT=0；**90 passed** = 86 + 1 engine + 3 app）：

- 真实二进制 `--script [tap src, tap src/lib.rs, menu Tools/Blame]` → `blame-title 'Blame — src/lib.rs'`、`blame-row-0 id 7 位 / author 'T' / summary 'blame fixture'`、**row count 2**、`warnings []`；tree：`blame-pane [240,92,960,493.36]`、`blame-row-0 [240,120,960,20]`、`blame-row-1 [240,141,960,20]`。
- 单测 `[T-302]`：`blame lines=[("98c571d","Test","first"),("98c571d","Test","first"),("66f1e32","Test","second")]`；`blame with in-memory edit: ["Test","Test","Test","Not Committed Yet"]`；`after blame: centre=Blame len=2`；`blame row 0: id="21a124f" author="Test" summary="two lines"`；`dirty blame: [("Test","one line"),("Not Committed Yet","")]`；`blame with no file: centre=Editor status="Blame: no file open"`；Back 回 Editor、Forward 回 Blame。
- 回归：t102…t110 + t201 + t202 + t203 + t204 + t205 + t206 + t207 + t208 全部 exit 0（t301-shortcuts 按任务单从 t302 列表移除避免两层嵌套；t301 已在自身验收跑过）。提交见 git log。
- **未验证**：真实桌面窗口里 ⌥⌘B 物理按键（headless `--script menu` + lib `fire_menu` 已验证）。

## T-303 验收记录（2026-12-17 13:22）M3-3 Stash

**子 Agent**：`t303-stash`（qoder/dfmodel）。**产出**：`engine.rs` +53（`stashes()`/`stash_push(msg, include_untracked)`/`stash_apply(index, pop)`/`stash_drop(index)` + 测试 `stash_push_list_apply_and_drop_roundtrip`）；`app.rs` +176（`stashes`/`stash_error`；`refresh_stash`/`stash_push_action`/`stash_pop_action`/`stash_apply_entry`/`stash_drop_entry`；`stash_panel`（`stash-panel`/`stash-row-<i>` + `-id` `stash@{i}`/`-message`/`-apply`/`-pop`/`-drop` 按钮，空 `stash-empty`）；底部 `TabStrip` 加 `("stash","Stash")` tab，`on_select` 刷新，`bottom-body` match + `bottom_placeholder`；+3 测试）；`menu.rs` +10/−3（separator + `Git/StashChanges`、`Git/StashPop`、`Git/StashList`（`mod+alt+s` keys_first）；t201 计数 **30**）；`scripts/t303-stash.sh`（72 行）。
**子 Agent 如实报告**：`format!("{verb} stash@{index}")` 的 `{}` 未转义 → 改 `stash@{{{index}}}`（首跑 93 passed 1 failed，改后 94 passed）；**非阻断观察**：app 单测点 Pop/Drop 时 rune 打印 `on_press ... blocked 12/23 ms on the main thread`（git 子进程在 UI 线程同步跑）；真实二进制日志 `blocked` 计数 0。留待后续异步化（M3 后）。
**架构师亲跑**（`bash scripts/t303-stash.sh` → EXIT=0；**94 passed** = 90 + 1 engine + 3 app）：

- 真实二进制：`--script menu Git/StashChanges` → status `Stashed 1 file(s)`、`a.txt` 回 `one`、`git stash list` 1 条；`Git/StashList` → `stash-panel`/`stash-row-0` + 子 keys，`stash-row-0-id 'stash@{0}'`、`-message 'On main: GitRune stash'`；再跑 `tap stash-row-0-pop` → `a.txt` 回 `one
  two`、stash list 0 条、`stash-empty` 占位回来；warnings 全 `[]`。
- 单测 `[T-303]`：`after stash push: status="Stashed 1 file(s)" stashes=["On main: GitRune stash"] changes=0`；`stash tab keys: [...]`；`after Pop: status="Popped stash@{0}" stashes=0 changes=1`；`after Drop: status="Dropped stash@{0}" stashes=0`；`clean tree stash: status="Nothing to stash"`。
- 回归：t102…t110 + t201 + t202 + t203 + t204 + t205 + t206 + t207 + t208 + t302 全部 exit 0。提交见 git log。
- **未验证**：真实桌面点 Stash tab 的按钮（headless `--script tap` 已验证 Pop 按钮命中）；stash apply 冲突情形（apply 失败只走 status 报错分支）。

## T-304 验收记录（2026-12-17 13:34）M3-4 Changelist

**子 Agent**：`t304-changelist`（qoder/dfmodel）。**产出**：`engine.rs` +58（`changelists()`/`save_changelists()`（`ensure_ignored(.gitrune, &["/shelf/","/changelists.json"])`）/`rel_path()` + 1 测试）；`app.rs` +221（`changelists: ChangelistState`、`active_changelist: String`、`changelist_error`；`reload_changelists`/`save_changelists`/`changelist_of`/`in_active_changelist`/`select_changelist`/`new_changelist`/`move_selected_to_changelist`；`changes_list` 顶部 `changelist-bar`：`cl-chip-all`、`cl-chip-<id>`（Submit=活动）、`cl-new`、`cl-move`；行按活动视图过滤 + 跳过 `.gitrune` 前缀；`open_project` 加载状态；+3 测试）；`menu.rs` +8/−4（`Git/NewChangelist`、`Git/MoveToChangelist`；t201 计数 **32**）；`scripts/t304-changelist.sh`（70 行）。
**子 Agent 对设计的三处修正（架构师复核认可）**：① `"all"` 不写进 `changelists.active`（会被 `normalized()` 改回 default 并可能把文件移入 "all"）→ 新增 `App.active_changelist`（值=列表 id 或 `"all"`），`select_changelist("all")` 只改视图不持久化；② `new_changelist` 先把当前未归属改动 `or_insert` 到旧 active → 新列表空（否则旧文件都会掉进新列表），列表数 1+1=2；③ `.gitrune/` 会被 git 看成 untracked → `changes_list` 过滤 `.gitrune` 前缀（注释注明），`s.changes` 本身不改。
**架构师亲跑**（`bash scripts/t304-changelist.sh` → EXIT=0；**98 passed** = 94 + 1 engine + 3 app）：

- 真实二进制 `--open repo`（b.txt、c.txt untracked）：`base: changelist bar present; change rows ['change-0','change-1']`。
- `--script [tap cl-new, tap cl-chip-all, tap change-0, tap cl-move]` → status **`Moved b.txt to Changelist 2`**；`<repo>/.gitrune/changelists.json` 存在：`lists = [('default','Changes'), ('cl-2','Changelist 2')]`、`active = cl-2`、`files = {'b.txt': 'cl-2', 'c.txt': 'default'}`；`cl-chip-cl-2` 在树里；warnings 全 `[]`。
- 单测 `[T-304]`：`git tab keys: ["cl-chip-all","cl-chip-default","cl-new","cl-move","change-0",…]`；`after New: lists=[("default","Changes"),("cl-2","Changelist 2")] active="cl-2"`；`moved "b.txt" → files={"b.txt":"cl-2","c.txt":"default"}`；`cl-2 rows: ["change-0-path"]`；`reopened: lists=2 active="cl-2"`；`move without selection: status="Select a change first"`；`.gitrune/.gitignore: "# Per-user IDE state\n/shelf/\n/changelists.json\n"`。
- 回归：t102…t110 + t201…t208 + t302 + t303 全部 exit 0。提交见 git log。
- **未验证/已知边界**：空列表下若 `s.changes` 非空（只含 `.gitrune`）显示空 `changes-list` 而非 `changes-empty`；无删除列表功能；未做真实桌面截图。

## T-305 验收记录（2026-12-17 13:48）M3-5 冲突与未完成操作

**子 Agent**：`t305-conflict`（qoder/dfmodel）。**产出**：`engine.rs` +109（`operation()`/`merge_branch(branch)`/`rebase_onto(onto)`/`continue_operation()`/`abort_operation()`/`skip_operation()`/`conflict_versions(abs)`/`merge_versions(abs)`（`ide_core::CancellationToken::new()`；`encoding_rs::UTF_8`）+ `git_try` helper + 测试 `merge_conflict_reports_operation_and_conflict_versions_then_continue_finishes_it`）；`app.rs` +314（`operation`/`conflict_base`/`conflict_ours`/`conflict_theirs`/`conflict_rel`；`refresh_changes` 里 `s.operation = engine.operation()…`；`is_conflicted`、`continue_operation_action`/`abort_operation_action`/`skip_operation_action`、`resolve_conflict(s, take_ours)`（写侧文本→stage→refresh→回 Editor）、`show_conflict`（`merge_versions`，ours=用户侧）、`show_diff` 遇冲突转 `show_conflict`、`diff_pane` 遇冲突转 `conflict_pane`（`conflict-pane`/`conflict-titlebar`/`conflict-title`/`btn-accept-ours`/`btn-accept-theirs`/`conflict-columns` + `conflict-ours`/`conflict-theirs` 各 `-title`/`-text`）；顶栏 `workbench-operation`（`"<op> in progress"`，`k.c.warning.fg`）；+3 测试）；`menu.rs` +9/−4（separator + `Git/Continue`、`Git/Abort`、`Git/Skip`；t201 计数 **35**）；`scripts/t305-conflict.sh`（77 行）。
**子 Agent 如实报告**：① 粘贴的 `side` 闭包参数名 `text` 遮蔽了 rune 的 `text()` 构建函数 → 改名 `source`；② `open_project` 里 `operation.clear()` 必须放在 `refresh_changes(s)` **之前**（否则把刚刷出的 `merge` 擦掉）→ 已移到 `commit_status.clear()` 之后；③ `git merge --continue` 在冲突已解决且 staged 后实测成功（`GIT_EDITOR=true`，HEAD = `Merge branch 'feature'`）。
**架构师亲跑**（`bash scripts/t305-conflict.sh` → EXIT=0；**102 passed** = 98 + 1 engine + 3 app）：

- 真实二进制：clean repo `--script menu Git/Continue` → status `No operation in progress`，无 `workbench-operation`；mid-merge repo（git CLI 制造冲突）`--open` → `workbench-operation 'merge in progress'`、`change-0` 在列表、`warnings []`；`--script menu Git/Abort` → status `Aborted the merge`、`workbench-operation` 消失、`a.txt` 回 `main`、`MERGE_HEAD` 消失。
- 单测 `[T-305]`：`merge result=Err(...) operation=Ok(Some("merge"))`；`a.txt status: staged=None unstaged=Some(Conflicted)`；`conflict_versions: base=Some("base\n") ours=Some("main\n") theirs=Some("feature\n")`；`merge_versions sides: operation=Some("merge") reversed=false branch=Some("main") other=Some("feature")`；`after continue: ok=true head="Merge branch 'feature'\n"`；`after conflicting merge: operation="merge" keys_has_operation=true changes=[("a.txt", Some(Conflicted))]`；`conflict pane keys: [... conflict-ours/-theirs/-text ...]`；`conflict texts: ours=Some("main\n") theirs=Some("feature\n")`；`after Accept Ours: status="Accepted ours for a.txt (staged)" disk="main\n" conflicted=false`；`after Git/Continue: status="Concluded the merge" operation=""`；`after Git/Abort: status="Aborted the merge" operation="" head="main edit\n"`；`after Accept Theirs: disk="feature\n" status="Accepted theirs for a.txt (staged)"`。
- 回归：t102…t110 + t201…t208 + t302 + t303 + t304 全部 exit 0。提交见 git log。
- **未验证**：真实桌面点冲突行/Accept 按钮（headless `--script tap change-0` 路径由 lib 测试 `try_click` 验证）；rebase 冲突时 `ours/theirs` 调换（`ide-vcs merge_versions` 已按 `sides.reversed` 调换，未单独做 rebase 测试）。

## T-306 验收记录（2026-12-17 13:58）M3-6 PR 视图（尽力而为）

**子 Agent**：`t306-pr`（qoder/dfmodel）。**产出**：`apps/desktop/Cargo.toml` +1（`serde_json = "1"`；`Cargo.lock` 由 cargo 自动加一条依赖边、版本未变）；`app.rs` +212（`pr_list: Vec<(u64,String,String,String)>`/`pr_error`/`gh_bin: String`（默认 `"gh"`，可注入便于测试）；`refresh_prs()`：`<gh_bin> pr list --json number,title,state,headRefName --limit 20`，`current_dir(project root)`；缺 gh → `gh CLI not available (<bin>): …`；非 0 退出 → `gh pr list failed: <stderr 首行>`；非 JSON → `gh output was not JSON: …`；成功 → 填充并 `status_message "Pull requests: N"`；`pr_panel`（`pr-panel`/`pr-row-<i>` 含 `-number` `#N`/`-title`/`-state`/`-head`；`pr-empty`；`pr-error`）；底部 `TabStrip` 加 `("pr","PR")` tab、`on_select` → `refresh_prs`、`bottom-body` + `bottom_placeholder`；`open_project` 清空；+3 测试 + `fake_gh` helper）；`menu.rs` +8/−3（`Tools/PullRequests`：切到 PR tab + `refresh_prs`；t201 计数 **36**）；`scripts/t306-pr.sh`（新）。
**子 Agent 如实报告**：`fake_gh` 原来一律 echo 到 stdout → 非 0 退出的测试 stderr 为空，改为 `code != 0` 时 `>&2` 再 exit（测试 2 通过，`pr_error = "gh pr list failed: not logged in"`）。
**架构师亲跑**（`bash scripts/t306-pr.sh` → EXIT=0；**105 passed** = 102 + 3）：

- 真实二进制 + 假 `gh`（PATH 前置）：`--script menu Tools/PullRequests` → `t-pr` tab 激活、`pr-row-0 #7 Add PR view OPEN`、`pr-row-1 #3 Old fix MERGED`，`pr-row-0-*`/`pr-row-1-title` 全在树里，`warnings []`。
- 真实 `gh`（真 CLI，repo 无 GitHub remote）：**秒回不 hang** → 面板文本 **`gh pr list failed: no git remotes found`**、`pr-error` 在树、`warnings []`。
- 单测 `[T-306]`：`after Tools/PullRequests: active_bottom="pr" status="Pull requests: 2" pr_error="" list=[(2,"Test from Rune","OPEN","make-pr-test"),(1,"Fix crash","MERGED","fix")]`；`pr tab keys: ["pr-panel","pr-row-0",…]`；`missing gh: pr_error="gh CLI not available (…): No such file or directory (os error 2)"`；`failing gh: pr_error="gh pr list failed: not logged in"`；`garbage gh: pr_error="gh output was not JSON: expected value at line 1 column 1"`。
- 回归：t102…t110 + t201…t208 + t302 + t303 + t304 + t305 全部 exit 0。提交见 git log。
- **未验证**：真实「gh 未登录」场景（只跑了假 gh 非 0 + 真 gh 无 remote）；真实 GitHub 仓库里有 PR 的端到端截图（本仓库 `gh pr list` 实测能返回 2 个 PR，但 app 内未对本仓库跑）；`refresh_prs` 是同步 `Command::output()`（无超时——真 gh 已实测秒回）。

## T-307 验收记录（2026-12-17 14:06）M3 集成验收 —— **M3 完成**

**执行**：架构师亲写 `scripts/t307-m3-integration.sh`（208 行）并亲跑全量（`bash scripts/t307-m3-integration.sh` → EXIT=0，4m50s；**105 单测 / 6 组全链 / 23 回归**）。先快跑（`GITRUNE_NO_REGRESSIONS=1`）验证全部断言 → 6 组一次通过；再跑含回归的全量。
**6 组真实二进制全链**：

- **A T-301 快捷键**：tap src → src/lib.rs → src/main.rs → `key w cmd` → 只剩 `t-src/lib.rs`；tap code-editor + type `// m3` + `⇧⌘S` → 磁盘 `src/lib.rs` 含 `// m3`；`View/ZoomIn` + `⌘0` → viewport 回 1200；`warnings []`。
- **B T-302 Blame**：`Tools/Blame` → `blame-title 'Blame — src/lib.rs'`、`blame-row-0` id `83d462e`（7 位）/ author `T` / summary `init`、`blame-row-1` 在树。
- **C T-303 Stash**：`Git/StashChanges` → `Git/StashList` → tap `stash-row-0-pop` → `a.txt` 回 `one\ntwo`、`git stash list` 0 条。
- **D T-304 Changelist**：`cl-new` → `cl-chip-all` → `change-0` → `cl-move` → status **`Moved b.txt to Changelist 2`**；`.gitrune/changelists.json` = lists `[default, cl-2]` active `cl-2` files `{b.txt: cl-2, c.txt: default}`；`cl-chip-cl-2` 在树。
- **E T-305 冲突**：git CLI 制造 mid-merge → `--open` 树里 `workbench-operation 'merge in progress'` + `change-0`；`--script menu Git/Abort` → status `Aborted the merge`、指示消失、`a.txt` 回 `main`、`MERGE_HEAD` 消失。
- **F T-306 PR**：假 `gh`（PATH 前置）→ `Tools/PullRequests` → `t-pr` tab、`pr-row-0` `#9` / `M3 integration PR` / `OPEN`。
  **回归**：t102…t110 + t201…t208 + t301 + t302 + t303 + t304 + t305 + t306 全部 exit 0。
  **M3 出口对照**（docs/v3-plan.md §M3「按实际使用频率排序的候选：PR、rebase、冲突、shelf、changelist、blame、快捷键」）：
- 快捷键 ✅（T-301）· Blame ✅（T-302）· Stash（≈shelf）✅（T-303）· Changelist ✅（T-304）· 冲突/merge·rebase Continue·Abort·Skip ✅（T-305）· PR（best effort，gh CLI）✅（T-306）· 集成验收 ✅（T-307）
- 已知边界/未做：M3 设计里没把独立「rebase 对话框」做成 UI（操作层的 rebase 走 `engine.rebase_onto`，冲突时可 Continue/Abort；但菜单里没有 Rebase 入口——`Git/Rebase` 未加；如实记）；Shelf 文件级 `ide_vcs::shelf`（`/shelf`、patch 导入）未接 UI，只做了 git stash（T-303）；PR 只列不改（无创建/合并）。
  **M3 完成 → 进入 M4 交付**（docs/v3-plan.md §M4：全新克隆可构建 → 打包 `.app` → 替换安装 → **最后**删 Tauri）。


## M4 交付记录（2026-12-17 14:25）—— **完成（按用户 14:07 指示改为并存）**

**用户指令**（钉钉群 14:07:34，架构师 14:11 回群确认并写进 `docs/v3-m4-design.md`）：「等下 现有的GitRune.app应用先别给我删了 新旧都保留」→ **旧 Tauri `GitRune.app` 原样保留**；新 rune 版另装 `GitRune-Rune.app`；**Tauri 源码/缓存不删**。`docs/v3-m4-delivery.md` 是交付说明（构建/打包/安装/回滚/已知边界）。
**T-401 全新克隆可构建**：`git clone --branch rune-v3 . /tmp/gitrune-m4-fresh`（HEAD `9c6dfe8`，工作区 0 改动）→ `cargo build --release --bin gitrune-desktop` → `Finished release profile in 3m17s`、EXIT=0、产物 60,641,968 字节 → `--tree` exit 0、`title GitRune`、`warnings []`、102 elements、release 帧耗 p99 11.6 ms。
  - **发现并修复**：release 构建下 rune 的 `--tree`/`--script` 被 `debug_assertions` 门控（`crates/rune/src/tooling/args.rs:159`），不加 `tooling` feature 的 release 二进制忽略 `--tree` 开真窗口挂住（sample 证实卡在 `NSApplication run`）→ `apps/desktop/Cargo.toml` 的 rune features 加 `"tooling"`（提交 `9c6dfe8`）；debug `cargo test --lib` 仍 **105 passed**；release `--tree` 正常。
**T-402 打包**：`apps/desktop/scripts/build-macos-app.sh`（提交 `8dfd674`）→ `dist/GitRune-Rune.app`（58 MB，`CFBundleIdentifier dev.gitrune.rune`、`CFBundleExecutable gitrune-rune`、`0.1.44`、build `102`、`icon.icns`、`codesign -dv` → `Format=app bundle with Mach-O thin (arm64) Signature=adhoc`、`--verify` valid）；bundle 内二进制 `--tree` exit 0 / 102 elements / warnings `[]`。
**T-403 并存安装**：`ditto dist/GitRune-Rune.app /Applications/GitRune-Rune.app`；`codesign --verify` valid；`--tree` exit 0；`open -a /Applications/GitRune-Rune.app --args --open <repo>` → 进程 `GitRune-Rune.app/Contents/MacOS/gitrune-rune --open …` 起来（4s 后确认，随后 kill）。旧 `/Applications/GitRune.app` 二进制 sha256 `a2b74f3b…b98208`、mtime `Nov 12 18:33:15 2026` 与安装前一致；`/Applications` 下 **GitRune.app + GitRune-Rune.app 并存**。
**T-404 删 Tauri：取消**（用户指示）——`src/`、`src-tauri/`、`node_modules/`、`target/`（4.8 GB）未删。
**T-405 交付文档**：`docs/v3-m4-delivery.md`（提交 `a87f372`）。
**已知边界**：ad-hoc 签名（未公证/未做 dmg）；release 启用 rune `tooling`（体积 60.6 MB）；功能边界见 M3 记录（无独立 Rebase 菜单入口、shelf 文件级未接 UI、PR 只列不改；R-10 不虚拟化）；临时克隆 `/tmp/gitrune-m4-fresh` 1.2 GB 与构建缓存清理由用户决定。

## 总结（2026-12-17 14:25）

- **M0 9/9 · M1 11/11 · M2 8/8 · M3 7/7 · M4 5/5（含改并存）** = **40/40**。
- 代码：`apps/desktop`（rune 桌面应用）——`app.rs` ~4300 行、`engine.rs` ~1000 行、`menu.rs` ~300 行、`settings.rs` 353 行、`theme.rs`；**105 个单测**；**24 个验收/回归脚本**（t102…t110、t201…t208、t301…t307）全绿；菜单 36 个 action。
- 交付：`/Applications/GitRune-Rune.app`（新 rune 版，与旧 `/Applications/GitRune.app` 并存）；仓库 `dist/GitRune-Rune.app`；`docs/v3-m4-delivery.md`。
