# rune-v3 · M1 执行日志（架构师）

> 对应任务书 §5.2 的 8 步；设计契约见 `docs/v3-m1-design.md`。每个任务记：派单、架构师亲跑的证据（T1/T2）、与任务单的出入。

## 任务状态

| ID     | 任务                               | 状态    | 证据                        | 提交      |
| ------ | ---------------------------------- | ------- | --------------------------- | --------- |
| T-101  | 引擎门面 `engine.rs`               | ✅ 完成 | T1（7/7 真实 git 仓库单测） | `d56c6f6` |
| T-102  | 应用骨架 + 欢迎页（M1 第 1、2 步） | 进行中  | —                           | —         |
| T-103  | 工作台三栏（第 3 步壳）            | 待派    | —                           | —         |
| T-104  | 项目树（左侧 kit Tree）            | 待派    | —                           | —         |
| T-105  | 变更列表（底部 Git tab）           | 待派    | —                           | —         |
| T-106  | Diff 视图（点变更文件）            | 待派    | —                           | —         |
| T-107  | 编辑器接入 `CodeEditor`            | 待派    | —                           | —         |
| T-108  | 保存链路 ⌘S → 磁盘                 | 待派    | —                           | —         |
| T-109  | 提交流程                           | 待派    | —                           | —         |
| T-110  | 日志视图                           | 待派    | —                           | —         |
| M1-INT | 8 步一条龙集成验收                 | 待派    | —                           | —         |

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
