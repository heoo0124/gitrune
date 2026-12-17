# rune-v3 · M1 设计契约（架构师，2026-12-17）

> M1 = 任务书 §5.2 的 8 步完整工作流。本文件是 M1 各任务单的共同契约：**模块边界、状态形状、引擎调用点、可测性**。
> 任务书 `v3-mission.md` 仍是唯一任务定义；与此文件冲突以任务书为准。证据仍按 T1/T2/T3 分级。

## 1. 已实证的前提（架构师在 HEAD `5b5dc4c` 上做的探针）

| 事实                                                              | 证据                                                                                                                                                                                                                              |
| ----------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 引擎 crate 可直接作为 `apps/desktop` 的 path 依赖编进 Rune 工作区 | 临时在 `apps/desktop/Cargo.toml` 加 `ide-vcs`/`ide-vfs`/`ide-workspace` path 依赖：`cargo metadata` exit 0；`cargo build -p ide-vcs` 25.8s 通过；`-p ide-vfs` 4.3s；`-p ide-workspace` 14.3s。探针改动已回滚（由 T-101 正式落盘） |
| 引擎是纯同步 Rust API，不依赖 Tauri/tokio runtime                 | `ide_vcs::Repo::discover/status/branch_info/log/diff_text/stage/commit/…`、`ide_vfs::{read_dir, load_text, save_text}`、`ide_workspace::RecentProjects::{load,list,touch}` 全是普通 `fn` 返回 `IdeResult<T>`                      |
| `0.1.39` 的最近项目文件可直接读                                   | `~/Library/Application Support/dev.gitrune.app/recent.json`（形态 `[{path,name,openedAtMs,branch}]`，`ide_workspace::recent::RecentProject` 正是这个结构）                                                                        |
| M0 两个屏幕遗留项已补验                                           | `docs/v3-m0-log.md` §5：T-009 解锁后真实窗口 1200×800 + live 截图；T-003 AX 读到原生菜单栏 10 项（Apple+应用+File/Edit/View/Navigate/Git/Tools/Window/Help）及各下拉项                                                            |

## 2. 架构（单向依赖，全部在 `apps/desktop/src/`）

```
main.rs        入口：build App（真实配置目录）→ rune::run / App::new(spec).run()
lib.rs         pub mod engine; pub mod app; pub mod theme;   （crate 名 gitrune_desktop）
engine.rs      【T-101】同步引擎门面 Engine —— 唯一直接 use ide_vcs/ide_vfs/ide_workspace 的地方
app.rs         【T-102…】App 状态、view()、事件处理（同步调用 Engine）、on_key；#[cfg(test)] 用 Runtime 驱动
theme.rs       【已完成 T-004】tokens.css → KitTheme；GitRuneTokens；gitrune_theme()
src/bin/t00*.rs【M0 探针，保留不动】
```

**分层规则**

- `engine.rs` 不知道 UI 类型（不出现 `rune` / `rune_kit` / `El`）。`app.rs` 不直接 `use ide_vcs::…`，只经 `Engine`。
- 不改 `crates/ide-*`（H8）。引擎 API 不够用 → 记录并报告，不在引擎里加东西。
- `app.rs` 的 `view(&App, &mut Cx<App>) -> El` 与所有事件处理都是**普通同步函数**：按钮 `on_press(|s: &mut App| app::open_project(s, path))` 里直接调 `Engine`。M1 的单仓库操作（status/diff/save/commit/log）都是毫秒级；异步/后台线程留到 M2 若需要。
- 颜色只用 `theme::gitrune_theme()` + `cx.with_kit(&s.theme, |cx| { let k = cx.kit(); … })` 的 `k.c.*` / `k.ty.*`；**Rust 源码零 `#hex`/`rgb()` 字面量（H5）**。组件用 rune-kit-core 的 `Sidebar*`/`SplitView`/`SplitPane`/`TabStrip`/`Button`/`Checkbox`/`Switch`/`Tree`/`TextInput`/`diff::*`；不手搓（H6/H7）。

## 3. `engine.rs` 契约（T-101 产出；后续任务只调用不改名）

```rust
pub type EngineResult<T> = Result<T, String>;   // IdeError::to_string() 即可

#[derive(Default)]
pub struct Engine {
    project: Option<Project>,   // 私有
    recents_dir: PathBuf,       // recent.json 所在目录（真实 = <data_dir>/dev.gitrune.app；测试传临时目录）
}
struct Project { root: PathBuf, repo: std::sync::Arc<ide_vcs::Repo> }   // Arc：M2 可跨线程

impl Engine {
    pub fn new(recents_dir: PathBuf) -> Self;                  // 不碰磁盘
    pub fn recents_dir(&self) -> &Path;
    // —— 欢迎页 ——
    pub fn recent_projects(&self) -> Vec<ide_workspace::RecentProject>;   // RecentProjects::load(dir).list()；文件不存在→空
    // —— 打开 ——
    pub fn open(&mut self, path: &Path) -> EngineResult<()>;   // Repo::discover(path)? → None=Err("不是 git 仓库")；root=repo.root() 绝对路径；成功后 Recents.touch(path, branch)（失败忽略）；再入 open 覆盖旧项目
    pub fn is_open(&self) -> bool;
    pub fn root(&self) -> Option<&Path>;
    // —— 读 ——
    pub fn branch_info(&self) -> EngineResult<ide_vcs::BranchInfo>;
    pub fn status(&self) -> EngineResult<Vec<ide_vcs::FileStatus>>;         // 路径：rel_path 仓库相对，path 绝对
    pub fn diff_unified(&self, rel_path: &str, staged: bool) -> EngineResult<String>; // repo.diff_text(&root.join(rel), staged, encoding_rs::UTF_8)
    pub fn log(&self, limit: u32) -> EngineResult<Vec<ide_vcs::Commit>>;    // repo.log(&ide_vcs::LogQuery { limit, ..Default::default() })
    pub fn read_dir(&self, abs_dir: &Path) -> EngineResult<Vec<ide_vfs::FileEntry>>; // ide_vfs::read_dir(abs_dir, &[])（.gitignore 生效；目录在前）
    pub fn load_text(&self, abs: &Path) -> EngineResult<ide_vfs::LoadedText>;        // ide_vfs::load_text(abs)
    // —— 写 ——
    pub fn save_text(&self, abs: &Path, text: &str, encoding: &str, has_bom: bool) -> EngineResult<f64>; // ide_vfs::save_text（原子写）
    pub fn stage(&self, abs_paths: &[PathBuf]) -> EngineResult<()>;   // repo.stage(paths)（绝对路径，引擎内部取 rel）
    pub fn unstage(&self, abs_paths: &[PathBuf]) -> EngineResult<()>;
    pub fn commit(&self, message: &str) -> EngineResult<String>;      // repo.commit(message, false, false) → 新 HEAD commit id。空消息引擎自身会拒绝
}
```

**T-101 的 T1 单测（必须全过）**：用 `tempfile`（dev-dependency 或自己 `std::env::temp_dir()`+唯一名）建临时 git 仓库（`git init` 用 `std::process::Command`，作者/邮箱用 `-c user.name=… -c user.email=…` 或 env 设置，别依赖全局 git 配置）：

1. `recent_projects()` 在空目录 → 空；`open()` 非 git 目录 → Err；git 仓库 → Ok，`root()` 为规范绝对路径；
2. 写 `a.txt` = "one\n" → `status()` 含 `a.txt` 且 `unstaged == Some(ChangeKind::Untracked)`；`stage([abs])` → `staged == Some(Added)`；`commit("first commit")` → 返回 40 位 hex；`log(10)` 第一条 `summary == "first commit"`；`status()` 空；`branch_info().head_commit == Some(id)`；
3. 改 `a.txt` 为 "one\ntwo\n" → `status()` `unstaged == Some(Modified)`；`diff_unified("a.txt", false)` 含 `+"two"`、含 `"a.txt"`（unified diff 文本）；`load_text` 返回新文本；`save_text(abs, "one\nthree\n", "utf-8", false)` 后 `std::fs::read_to_string` 真的是 "one\nthree\n"；
4. `open()` 成功后 `recent_projects()` 含刚打开路径；
5. `Engine` 可放进 `Arc` 跨线程（`fn assert_send_sync<T: Send + Sync>() {}` 对 `Engine`/`Arc<Repo>` 断言——编译即证）。
   `apps/desktop/Cargo.toml` 需加（`[dependencies]`）：`ide-vcs = { path = "../../crates/ide-vcs" }`、`ide-vfs = { path = "../../crates/ide-vfs" }`、`ide-workspace = { path = "../../crates/ide-workspace" }`、`dirs = "6"`、`encoding_rs = "0.8"`；`[dev-dependencies]`：`tempfile = "3"`。**不得改根 `Cargo.toml`**。

## 4. `app.rs` 状态与视图契约（T-102 起逐步长出；每步只增不删）

```rust
pub enum Route { Welcome, Workbench }

pub struct App {
    pub engine: Engine,
    pub route: Route,
    pub theme: KitTheme,            // State::default() 调一次 theme::gitrune_theme()
    pub recents: Vec<ide_workspace::RecentProject>,
    // 工作台
    pub sidebar: PaneState, pub center_drag: TabDragState, pub bottom_drag: TabDragState, // t008 同款
    pub split_ratio: f32,           // 0.72
    pub sidebar_collapsed: bool,
    pub branch: String,             // 显示用："main" / "detached" / ""
    pub status_message: String,     // 底部状态行（T3 不算证据，仅辅助）
    // T-103/T-105/T-110 …逐步增加：changes, selected_change, tree, open doc, diff, git_log, commit_message, active_* 等
}
pub fn view(s: &App, cx: &mut Cx<App>) -> El;      // route 分流
pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool;   // ⌘S 等
```

**真实配置目录**（主程序用）：`dirs::data_dir()` → macOS 为 `~/Library/Application Support` → 拼 `dev.gitrune.app`（与 0.1.39 的 `tauri.conf.json identifier` 一致 → 直接读到真实 `recent.json`）。**环境变量覆盖**：`GITRUNE_RECENTS_DIR` 若非空则用它（e2e/截图脚本用临时目录，**绝不写用户的真实 recent.json**）。
**CLI 额外参数**（`rune::extra_args()`，rune 自己的 `--snap/--tree/--script/--size` 已被剥离）：`--open <路径>` 存在则启动即打开该仓库进工作台（自动化/截图用）；无参数 → 欢迎页（M1 第 1 步）。

**可测性**：`app.rs` 的 `#[cfg(test)] mod tests` 一律 `let mut rt = Runtime::new(App::test(temp_dir), view, (1200.0, 800.0), Env::new(true, 1.0)); rt.frame(0.0); … rt.try_click("key")`；`App::test(dir)` 用传入的临时 recents 目录构造。切主题后断言颜色要先 `rt.settle_all()`（T-007 坑）。带文字的断言注意 kit 的 `El::isolate` 会给 tab 文本包 `\u{2068}…\u{2069}`（T-008 坑）。

## 5. M1 八步 ↔ 任务 ↔ 关键元素 key（验收脚本与人类路径共用）

| 步  | 用户操作                            | 任务                    | 关键元素 key（探针/测试用）                                                                                                                                      |
| --- | ----------------------------------- | ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | 无参数启动 → 欢迎页（不是空白）     | T-102                   | 根 `welcome-root`；标题文本 `"GitRune"`                                                                                                                          |
| 2   | 欢迎页列出最近项目，可点击          | T-102                   | 每个最近项目一行 `recent-<i>`（`Button` 或 `SidebarRow`），文本=项目名                                                                                           |
| 3   | 点项目 → 主界面：左侧树 + 底部变更  | T-102/T-103/T-104/T-105 | `pane-left`（Sidebar 含 kit `Tree`，行 key 为相对路径）、`pane-center`、`pane-bottom`（TabStrip：`tab-git`/`tab-commit`/`tab-log`）                              |
| 4   | 点变更文件 → 显示 diff，增删有颜色  | T-105/T-106             | 变更行 `change-<i>`（文本含 rel_path）；diff 根 `diff-view`（kit `DiffView`），删行/加行颜色由 `DiffLook::from_kit` 的 `danger`/`success` 语义色出               |
| 5   | 打开文件打字 → 文字出现，有语法高亮 | T-104/T-107             | `CodeEditor` key `code-editor`，`.language(<由扩展名映射>)`，`.on_edit(\|s\| &mut s.open.as_mut().unwrap().code)`，`.on_key(app::on_key)`                        |
| 6   | ⌘S → 磁盘文件真的变了（cat 验证）   | T-108                   | `app::on_key` 判 `ev.is_command('s')` → `save_current` → `engine.save_text` → 磁盘字节变；`status_message` 更新为 `Saved <file>`（仅辅助）                       |
| 7   | 填信息提交 → `git log` 出现该提交   | T-109                   | Commit 页：`commit-message`（`TextInput::new(&s.commit_message)` 或 `rune::text_input`）、`btn-stage-all`、`btn-commit`（stage-all → commit → 刷新 changes/log） |
| 8   | 打开日志 → 列表看到该提交           | T-110                   | 底部 `tab-log` → 日志列表 `log-row-<i>`（文本 `"<short_id> <summary>"`）                                                                                         |

**证据口径**：每条验收都要 T1（真实磁盘/git 状态：`git log`、`git status`、`cat`/`fs::read`）或 T2（`--snap` 截图 / `--tree` 元素），**T3 的状态栏文字不算**。每条任务自己的 `#[cfg(test)]` 用临时真实仓库（`git init` + 文件）驱动同一 `view` 的 `Runtime`，对模型状态与渲染元素断言。

## 6. 任务顺序（依赖）

`T-101 引擎门面 → T-102 应用骨架+欢迎页 → T-103 工作台三栏 → T-107 编辑器接入 → T-108 保存链路 → T-104 项目树 → T-105 变更列表 → T-106 Diff → T-109 提交 → T-110 日志 → M1 集成验收（8 步一条龙，headless + 真二进制 --script/--snap）`
（与任务书依赖表的出入：T-104 在 T-107 之后做，因为它的「点文件」要落到 T-107 的打开文档；T-107 不依赖 T-104。）
