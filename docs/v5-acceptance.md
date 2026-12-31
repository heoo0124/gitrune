# GitRune V5 · 终验收官文档（docs/v5-acceptance.md）

> 生成：2026-12-27（final-pass worker，lead 指令 V5 FINAL PASS）。本文档每个数字都注来源文件路径；
> 逐项判定原表在 %TEMP%\v5w4..v5w13\coverage.md（10 份）与 docs/v5-log.md W1–W3 内联段。
> 口径 = docs/v5-lessons.md §1（同屏字段集 diff + 证据）；证据形态 = rune `--snap`/`--tree`（§4.12）。

## 1. 头部

| 项 | 值 | 来源 |
|----|----|------|
| 日期 | 2026-12-27（终验执行窗口 2026-12-26 22:48 → 12-27 00:2x） | 本运行 |
| 分支/链 | rune-v5；代码 HEAD = `de75ed0`（W13）。终验期间 lead 另落文档提交 `5f8316c`（v5-lessons §10，非代码） | `git log --oneline` @E:\AIProjects\gitrune |
| 链长 | `git rev-list --count main..de75ed0` = **22**（构成：scaffold 1 + W1–W13 代码 15 条[含 W4 三分提交/dd8454e 校形] + docs 6 条；分支线总计 23 含 5f8316c）。lead 简报口径 24——以实测为准，差异属计数基线（fork 点 c134dd2 起算） | `git rev-list --count` 实测 |
| 版本 | `gitrune-desktop 0.5.0-alpha1` | exe `--version` 原样输出 |
| rune | `fe9b5cfd5409a32d66958d3ecad4645197ae2c75`（dev） | apps/desktop/Cargo.lock:2052 |
| 工具链 | stable-msvc；PE 头亲验 `SizeOfStackReserve = 16777216`（build.rs `/STACK:16777216`，未过 editbin） | E:\rust-target\debug\gitrune-desktop.exe 字节读头 + apps/desktop/build.rs |
| exe | 22:43:42 构建（444 测绿后），终验全程复用未重编 | LastWriteTime + v5-log W13 复验段 |

## 2. 总量表（21 屏 × items × 状态汇总）

分类桶（机器口径，逐行取自各 coverage.md 的 status/verdict/class 列；映射规则见 `node %TEMP%\v5final\tools\extract-coverage.cjs` 头注）：
**PASS族** = 已实装且有证据（present/WIRED/IMPL/FILL/PASS+unit）；**PART族** = 已移植带申报差（part/unit-纯模型/rule/ipc）；**NOTE族** = 记账顺延（note/toast-parity/context）；**STUB** = 挂件出提示；**DEFER** = 归属后片（含 blocked）；**ABSENT** = 未做（三问登记）；**ABSENT-PARITY** = 参照侧亦不可达/政策排除（macOS 支、unbound、absent-by-policy）。

| 屏 | 名称 | 切片 | items | PASS族 | PART族 | NOTE族 | STUB | DEFER | ABSENT | ABSENT-PARITY | 逐行表来源 |
|----|------|------|-------|--------|--------|--------|------|-------|--------|---------------|--------------|
| G1 | 欢迎页 Welcome | W1 | 59 | 55 | 0 | 4 | 0 | 0 | 0 | 0 | docs/v5-log.md:6 (内联)（内联计数；逐行表文件已失） |
| G2 | 工作台窗体 | W2 | 106 | — | — | — | — | — | — | — | docs/v5-log.md:15 (内联)（**LEDGER-LOST**：%TEMP%\v5w2\coverage.md 不在盘，仅日志叙述） |
| G3 | 顶栏三下拉+菜单条 | W2 | 37 | — | — | — | — | — | — | — | docs/v5-log.md:15 (内联)（**LEDGER-LOST**：%TEMP%\v5w2\coverage.md 不在盘，仅日志叙述） |
| G4 | 项目树 | W3 | 108 | 85 | 0 | 0 | 18 | 0 | 5 | 0 | docs/v5-log.md:21 (内联)（内联计数；逐行表文件已失） |
| G5 | 编辑器 Tab 条 | W4 | 78 | 38 | 0 | 0 | 18 | 0 | 22 | 0 | %TEMP%\v5w4\coverage.md |
| G6 | 编辑器表面 | W4 | 51 | 24 | 0 | 0 | 9 | 0 | 18 | 0 | %TEMP%\v5w4\coverage.md |
| G7 | Local Changes | W5 | 47 | 35 | 0 | 0 | 11 | 0 | 1 | 0 | %TEMP%\v5w5\coverage.md |
| G8 | Commit 面板 | W5 | 60 | 52 | 0 | 0 | 4 | 0 | 4 | 0 | %TEMP%\v5w5\coverage.md |
| G9 | Log 三栏 | W7 | 124 | 65 | 34 | 0 | 3 | 12 | 10 | 0 | %TEMP%\v5w7\coverage.md |
| G10 | Diff 视图 | W6 | 67 | 49 | 5 | 0 | 1 | 8 | 4 | 0 | %TEMP%\v5w6\coverage.md |
| G11 | Stash | W9 | 49 | 37 | 8 | 0 | 0 | 3 | 1 | 0 | %TEMP%\v5w9\coverage.md |
| G12 | Console | W9 | 27 | 21 | 5 | 0 | 0 | 0 | 1 | 0 | %TEMP%\v5w9\coverage.md |
| G13 | Worktrees | W10 | 31 | 24 | 7 | 0 | 0 | 0 | 0 | 0 | %TEMP%\v5w10\coverage.md |
| G14 | 冲突/进行中操作 | W10 | 70 | 38 | 16 | 0 | 0 | 14 | 2 | 0 | %TEMP%\v5w10\coverage.md |
| G15 | GitHub PR | W11 | 106 | 37 | 40 | 0 | 9 | 19 | 1 | 0 | %TEMP%\v5w11\coverage.md |
| G16 | 原生菜单 | W12 | 109 | 93 | 0 | 0 | 0 | 0 | 0 | 16 | %TEMP%\v5w12\coverage.md |
| G17 | 键位表 | W12 | 231 | 49 | 7 | 127 | 0 | 35 | 0 | 13 | %TEMP%\v5w12\coverage.md |
| G18 | 状态栏 | W8 | 20 | 16 | 3 | 0 | 0 | 0 | 1 | 0 | %TEMP%\v5w8\coverage.md |
| G19 | 通知系统 | W8 | 111 | 78 | 22 | 0 | 0 | 0 | 11 | 0 | %TEMP%\v5w8\coverage.md |
| G20 | Settings 对话框 | W13 | 200 | 145 | 17 | 34 | 4 | 0 | 0 | 0 | %TEMP%\v5w13\coverage.md |
| G21 | 模态对话框 | W13 | 42 | 30 | 4 | 8 | 0 | 0 | 0 | 0 | %TEMP%\v5w13\coverage.md |
| **计** |  |  | **1733** | **971** | **168** | **173** | **77** | **91** | **81** | **29** |  |

**1733 口径核对**（`node %TEMP%\v5final\recount.cjs` 输出在案）：
- docs/v5-gap-data/g01..g21.json `items` 数组重算 = **1733**（逐文件 59+106+37+108+78+51+47+60+124+67+49+27+31+70+106+109+231+20+111+200+42）。
- 机器逐行数得 **1423** 行（G5..G21 + G18/G19 无表头列的 W8 段按词表锚定），与 gap items 每屏**全等，无漏行无重类**（各屏 missing-ids 空，见 coverage-raw.json）。
- 其余 310 行 = W1–W3：G1 59（v5-log 内联：55 命中 + 4 登记未达）+ G4 108（内联 85/18/5）+ **G2 106 + G3 37 = 143 行逐表文件已丢失**（%TEMP%\v5w2 目录仅剩 recents/repo 子目录，无 coverage.md/png/tree）——按「找不到就当找不到」原则标 **LEDGER-LOST**，不猜数。
- 恒等式：1423（机器） + 59（G1 内联） + 108（G4 内联） + 143（G2+G3 失表） = **1733** ✔（recount.cjs 末行 true）。
- 21 屏合计行与 §8-4 补跑后状态：连跑纪律见 §5 各切片；本轮无因终验新增的代码改动（终验期间仓库仅 docs 两提交 5f8316c/d187d89）。

## 3. 每屏摘要 · 来源 · 截图

截图 = %TEMP%\v5final\wall\N-screen.png（21 张，映射与 provenance 见 %TEMP%\v5final\wall\wall-map.md + manifest.json）。
journey 列 = 本轮终验动线复拍（R4 65/65，%TEMP%\v5final\journey\results.json + evidence-run.log）。

| 屏 | 一行摘要（关键命中样例） | coverage 来源 | wall 截图 |
|----|--------------------------|---------------|-----------|
| G1 欢迎页 Welcome | welcome-open/clone/gear + recent-0 行（journey j01 复拍：83KB png，rc=0） | docs/v5-log.md:6 (内联) | 1-screen.png |
| G2 工作台窗体 | title-bar-captions + workbench-root + stripe-button-* + 工具窗骨架（journey j02 复拍） | docs/v5-log.md:15 (内联) | 2-screen.png |
| G3 顶栏三下拉+菜单条 | ☰ main-menu-button → menu-title-git 30 行 IDEA 序 + 加速键列（journey j08 / v5w12lead） | docs/v5-log.md:15 (内联) | 3-screen.png |
| G4 项目树 | tree-row VCS 配色（机检 j02：modified #c4a000 / untracked #da7a90 / clean #000000，light 级联）+ 双击展开 src/（j02b）；dark 精确 hex = W3 账本 b1d7ff/b3dfb7/ecccad/f5c5c2 | docs/v5-log.md:21 (内联) | 4-screen.png |
| G5 编辑器 Tab 条 | tab-strip + editor-tab-dot-tab2 脏标 + 标题 'repo – README.md'（journey j05 字节复验） | %TEMP%\v5w4\coverage.md | 5-screen.png |
| G6 编辑器表面 | find-bar + counter 1/1 + Replace All 落盘（W4 g04；g09 inline-new-file = kit 边界 FAIL 记录在案） | %TEMP%\v5w4\coverage.md | 6-screen.png |
| G7 Local Changes | Changes 树 checked/unchecked 态（journey j06: 'README.md checked' + 'Unversioned Files unchecked'） | %TEMP%\v5w5\coverage.md | 7-screen.png |
| G8 Commit 面板 | message→提交→balloon '2 files committed'（W5 g02 png）；amend/历史环/stage 全字节证 | %TEMP%\v5w5\coverage.md | 8-screen.png |
| G9 Log 三栏 | 8 行 log + 8 图元（多车道 w≥26 ×5）+ dd.MM.yyyy 列 ×10 + refs a11y 名 [branch main/tag v1.0/branch feature] + merge 行 selected（journey j03 全绿） | %TEMP%\v5w7\coverage.md | 9-screen.png |
| G10 Diff 视图 | diff host 32 件 + 工具条 7 键 + '1 difference' 计数 + 行号双边（journey j04：late.py ((does not exist) ↔ 00dc5cd4)） | %TEMP%\v5w6\coverage.md | 10-screen.png |
| G11 Stash | stash-row 与 `git stash list` 逐字（journey j10：'On main: journey pre-seed stash'） | %TEMP%\v5w9\coverage.md | 11-screen.png |
| G12 Console | cmd 'HH:MM:SS Commit' + info 行成对（W9 g02 png；choke-point 单一注入口） | %TEMP%\v5w9\coverage.md | 12-screen.png |
| G13 Worktrees | wt-row ×3 vs `git worktree list --porcelain` 字节互证（W10 g01；lead wt.png） | %TEMP%\v5w10\coverage.md | 13-screen.png |
| G14 冲突/进行中操作 | 三面板合并编辑器 + 决策钮 oneside 字节 = yours\ntheirs + 自动续作（W10 g13/g11 png） | %TEMP%\v5w10\coverage.md | 14-screen.png |
| G15 GitHub PR | PR 卡 5→3 opens / 49px rect / DRAFT pill / info line（W11 g07；argv+ghargv 对账） | %TEMP%\v5w11\coverage.md | 15-screen.png |
| G16 原生菜单 | 12 菜单 label+TAB+accel 逐字节 = 参考臂（W12 g02 ×12 全中）；ledger 309 = IMPL 84→90(W13)/BLOCKED 88→82/TOAST 137 | %TEMP%\v5w12\coverage.md | 16-screen.png |
| G17 键位表 | KEYMAP_G17=326 绑定行钉回参考文件 + 60 行键位页（W13 g09 png） | %TEMP%\v5w12\coverage.md | 17-screen.png |
| G18 状态栏 | status-* 十字件 + caret/eol/enc/indent/clock 值全中（journey j11 closeup 1440x600） | %TEMP%\v5w8\coverage.md | 18-screen.png |
| G19 通知系统 | Fetch failed 气球 + fatal stderr 体 + role=alert + 进度条 96px（W9 g04 / W8 run13 141/141） | %TEMP%\v5w8\coverage.md | 19-screen.png |
| G20 Settings 对话框 | Settings 卡 980×720 + 页面树 + OK/Cancel/Apply（journey j09 532 元素 rc=0；W13 185 断言） | %TEMP%\v5w13\coverage.md | 20-screen.png |
| G21 模态对话框 | Merge 对话框全字段 + --no-ff 真双父提交（W13 g23 png + git 事实） | %TEMP%\v5w13\coverage.md | 21-screen.png |

## 4. Engine 对齐表（脚本生成：node %TEMP%\v5final\tools\engine-align.cjs → tools/engine-align.json）

对照面：`apps/desktop/src/engine.rs` `impl Engine` 全部 pub 方法（**130**，机器抽取）vs `src-tauri/src/commands/*.rs` 的 `#[tauri::command]` 函数（**195**，逐文件：vcs 81 / window 28 / app 24 / github 11 / doc 12 / fs 12 / window_group 9 / clipboard 3 / bytes 3 / history 3 / workspace 3 / caches 2 / fonts 2 / env 1 / window_drag 1 / mod 0）。

| 维度 | 计数 | 说明 |
|------|------|------|
| facade 同名对齐 | **89** | 方法名 == Tauri 命令名（清单见 engine-align.json `aligned[]`） |
| facade 改名镜像 | **24** | 下表逐条（镜像目标命令 + 理由，引 engine.rs doc-comment / v5-log 切片段） |
| facade 壳内专用 | **17** | 无 IPC 对应物（构造/缓存/目录/UI 模型助手），列于 engine-align.json `shellOnly[]` |
| 恒等式(facade) | 130 = 89 + 24 + 17 ✔ |  |
| 参照命令被镜像 | **93** = 89 同名 + 4 仅经改名覆盖（doc_edit / settings_get / vcs_operation / vcs_remote） | 其余 7 个改名目标（vcs_log、vcs_file_at、settings_set、vcs_diff_revisions、vcs_delete_branch、vcs_delete_tag、vcs_fetch→vcs_remote(Fetch)）同时有同名件 |
| 参照命令未覆盖 | **102** | 见下表按域分组 |
| 恒等式(commands) | 195 = 93 + 102 ✔ |  |

### 4.1 改名镜像（24 条，逐条注明目标与原因）

| facade 方法 | 镜像命令 | 原因（来源注记） |
|-------------|----------|------------------|
| `check_file_at` | `vcs_file_at` | root-scoped variant (single-root NOTE) |
| `doc_edit_text` | `doc_edit` | whole-text case; ChangeSet deviation declared (engine.rs doc) |
| `resolve_rev` | `vcs_log` | resolve via log{branch,limit:1}; no rev_parse command (W7 NOTE) |
| `settings_effective` | `settings_get` | effective-settings read (W13) |
| `settings_set_project` | `settings_set` | project-scope call shape (W13) |
| `updated_counts` | `vcs_diff_revisions` | HEAD..upstream count shape (ops.ts:318 per doc) |
| `vcs_cherry_pick` | `vcs_operation` | GitOperation::CherryPick (W7) |
| `vcs_delete_branch_info` | `vcs_delete_branch` | returns DeletedBranch restore payload (W8 doc) |
| `vcs_delete_branch_restorable` | `vcs_delete_branch` | restore-capable variant (W8) |
| `vcs_delete_remote_branch` | `vcs_remote` | RemoteOp::DeleteBranch (W8 balloon action) |
| `vcs_delete_remote_tag` | `vcs_remote` | RemoteOp::DeleteRemoteTag (W8) |
| `vcs_delete_tag_restorable` | `vcs_delete_tag` | returns DeletedTag (W8) |
| `vcs_fetch_cancellable` | `vcs_remote` | RemoteOp::Fetch (src-tauri has no bare vcs_fetch; ide-host RemoteOp::Fetch commands.rs:103; + cancellation token W8) |
| `vcs_head_message` | `vcs_log` | HEAD limit:1 query shape (commitStore.ts:164 per doc) |
| `vcs_op_run` | `vcs_operation` | in-progress continue/abort/skip arms (W10) |
| `vcs_pull_from` | `vcs_remote` | RemoteOp::PullFrom (W13 Pull dialog) |
| `vcs_push` | `vcs_remote` | RemoteOp::Push (engine.rs doc; W2 declared deviation) |
| `vcs_push_branch` | `vcs_remote` | RemoteOp::PushBranch (W11 create-PR flow) |
| `vcs_push_cancellable` | `vcs_remote` | RemoteOp::Push cancellable (W8) |
| `vcs_reset` | `vcs_operation` | GitOperation::Reset (W7) |
| `vcs_reset_to_upstream` | `vcs_remote` | RemoteOp::ResetToUpstream (W13) |
| `vcs_revert` | `vcs_operation` | GitOperation::Revert (W7) |
| `vcs_update` | `vcs_remote` | RemoteOp::Pull merge-style (engine.rs doc) |
| `vcs_update_cancellable` | `vcs_remote` | RemoteOp::Pull cancellable (W8) |

### 4.2 壳内专用（17 条，无参照 IPC 对应物）

`app_log_dir` · `apply_git_executable` · `branch_info` · `branch_label` · `close_project` · `config_dir` · `doc_is_dirty` · `documents` · `home_dir` · `is_git` · `is_open` · `new` · `recents_dir_from_env` · `root` · `settings_global_base` · `vcs_branch_exists` · `write_file_text`（引擎生命周期/路径/文档镜像位；逐项语义见 engine.rs 行内 doc-comment）

### 4.3 参照命令未覆盖清单（102 条，按域分组计数 + 全名）

| 域 (文件) | 计数 | 命令 |
|-----------|------|------|
| app.rs | 16 | `app_info` `cancel_request` `cancel_task` `light_edit_open` `log_frontend` `project_current` `project_rename` `project_roots` `project_trust_add_location` `project_trust_list` `project_trust_remove_location` `project_trust_set` `project_trust_status` `settings_export` `settings_import` `settings_read_jetbrains` |
| bytes.rs | 3 | `fs_probe` `fs_read_image` `fs_read_range` |
| caches.rs | 2 | `app_restart` `caches_schedule_invalidation` |
| clipboard.rs | 3 | `clipboard_file_list` `clipboard_has_files` `clipboard_set_file_list` |
| doc.rs | 3 | `doc_ui_mode` `history_content` `history_list` |
| env.rs | 1 | `env_reload` |
| fonts.rs | 2 | `system_font_families` `user_font_data` |
| fs.rs | 3 | `fs_compare_directories` `fs_copy_merge` `fs_create_file_bytes` |
| history.rs | 3 | `history_list_dir` `history_put_label` `history_restore` |
| vcs.rs | 25 | `vcs_apply_patch` `vcs_block_history` `vcs_compare_paths` `vcs_compare_scope` `vcs_create_patch` `vcs_diff_text` `vcs_diff_with_worktree` `vcs_has_hook` `vcs_log_details_batch` `vcs_open_external_log` `vcs_patch_preview` `vcs_restore_head` `vcs_reword` `vcs_roots` `vcs_shelf_delete` `vcs_shelf_diff` `vcs_shelf_import` `vcs_shelf_patch` `vcs_shelf_rename` `vcs_shelve` `vcs_shelves` `vcs_stage_patch` `vcs_undo_commit` `vcs_unshelve` `vcs_write_patch` |
| window.rs | 28 | `app_build_info` `app_cancel_quit` `app_check_update` `app_cli_install` `app_cli_uninstall` `app_install_update` `app_log_location` `app_quit` `app_startup_update_check` `menu_configure` `menu_model` `menu_refresh` `menu_set_disabled` `window_close_context` `window_cycle` `window_flash_taskbar` `window_is_fullscreen` `window_new` `window_open_comparison` `window_open_deployment` `window_open_file_in_new_window` `window_open_files` `window_open_project` `window_open_projects` `window_open_settings` `window_set_titlebar_height` `window_take_launch` `window_toggle_fullscreen` |
| window_drag.rs | 1 | `window_start_drag` |
| window_group.rs | 9 | `window_group_cancel_close` `window_group_close` `window_group_close_tabs` `window_group_current` `window_group_detach` `window_group_merge` `window_group_reorder` `window_group_restore` `window_group_select` |
| workspace.rs | 3 | `workspace_attach` `workspace_create` `workspace_update` |

归属注记：window/window_group/bytes/caches/fonts/env/clipboard/history 全域 = 桌面多窗与渲染辅助（本壳单窗自绘，v5-log W4/W7 单窗申报）；`vcs_shelf*`/`vcs_undo_commit`/`vcs_reword`/`vcs_apply_patch` 等 vcs 侧 25 条 = W14/W15 候补（Shelf/Patch 族 v5-log W5/W10 已登记）；app 侧 trust/settings_import 族 = W13 D-67/D-68 三问登记。**github 域 0 未覆盖**（14 门面件全镜像）。

## 5. 测试 / 证据总账

### 5.1 lib 测试轨迹（13 点，每值有原样输出锚）

| 切片 | W1 | W2 | W3 | W4 | W5 | W6 | W7 | W8 | W9 | W10 | W11 | W12 | W13 |
|------|----|----|----|----|----|----|----|----|----|-----|-----|-----|-----|
| passed | 28 | 52 | 81 | 121 | 151 | 185 | 226 | 276 | 311 | 345 | 385 | 412 | **444** |
| 锚 | v5-log:10 | v5-log:18 | v5-log:25 | v5-log:37 | %TEMP%\v5w5\test-VERIFIED-final2.log | %TEMP%\v5w6\test12.log | %TEMP%\v5w7\test11.log | %TEMP%\v5w8\test-final.log | %TEMP%\v5w9\test-final.log | %TEMP%\v5w10\test-final.log | %TEMP%\v5w11\test-final2.log | %TEMP%\v5w12\test-final.log | %TEMP%\v5w13\test-restored.log（444/0 全样） |

### 5.2 取证 run 终值（机器 walk 各 results.json；W4 为 tuple 形制已归一）

| 切片 | 断言组 | 场景组 | PASS | FAIL | 文件 |
|------|--------|--------|------|------|------|
| W4 | 13 | 13 | 12 | 1 | %TEMP%\v5w4\results.json |
| W5 | 26 | 17 | 26 | 0 | %TEMP%\v5w5\results.json |
| W6 | 27 | 16 | 27 | 0 | %TEMP%\v5w6\results.json |
| W7 | 66 | 24 | 66 | 0 | %TEMP%\v5w7\results.json |
| W8 | 141 | 19 | 141 | 0 | %TEMP%\v5w8\results.json |
| W9 | 144 | 19 | 144 | 0 | %TEMP%\v5w9\results.json |
| W10 | 154 | 19 | 154 | 0 | %TEMP%\v5w10\results.json |
| W11 | 175 | 24 | 175 | 0 | %TEMP%\v5w11\results.json |
| W12 | 88 | 18 | 88 | 0 | %TEMP%\v5w12\results.json |
| W13 | 185 | 26 | 185 | 0 | %TEMP%\v5w13\results.json |
| **计** | **1019** | **195** | **1018** | **1** |  |

唯一 FAIL = W4 g09 inline-new-file 字段 `focusable=False`（virtual_rows 内 TextInput 的 headless 焦点图边界，同错两次按纪律停表记 kit 边界；磁盘创建路径由绿测 w3_new_file_creates_on_disk_and_reveals 覆盖）——%TEMP%\v5w4\results.json 原样 + v5-log W4 复验段。
W1–W3 的取证组数（14+3 / lead 3 / lead 独立链）按 v5-log 叙述计账，**盘上 dump 文件已失**（目录空，见 §2 口径核对），故不进 5.2 合计。

### 5.3 本轮 journey 复拍（终验动线，非重复计账入 5.2）

R1 47/61 → R2 54/68 → R3 54/65 → **R4 65/65**（每轮 FAIL 全部 root-cause 后修脚本口径再重跑：R1 为 tap-reopen-off 前的初版，其 results.json 被后续轮覆盖，47/61 数记于 lead 汇报与本节；R2/R3 产物 results-r2.json / results-r3.json / evidence-run2.log / evidence-run3.log 留盘可查）。R4 终值 = %TEMP%\v5final\journey\results.json + evidence-run.log（65 条全 PASS）。

### 5.4 偏差编号总表 D-1..D-75（一条一行；机器采集 tools/extract-ledger.cjs → deviations.json，碎片行以 v5-log 申报段代正并双引）

| # | 一句概括 | 归属/来源 |
|---|----------|-----------|
| D-1 | 状态栏时钟保留（参照无时钟；bar 高 34 vs 30 NOTE） | W8 · docs/v5-log.md:143 (W8) |
| D-2 | notifications.json 持久化（参照纯内存） | W8 · docs/v5-log.md:143 (W8) |
| D-3 | HH:MM 固定 +08:00（无 chrono） | W8 · docs/v5-log.md:143 (W8) |
| D-4 | 保存成功 = transient status-info（参照静默） | W8 · docs/v5-log.md:143 (W8) |
| D-5 | 复制提示走 status-info | W8 · docs/v5-log.md:143 (W8) |
| D-6 | 单根仓库（inRepos 复数形态保留但恒 1） | W8 · docs/v5-log.md:143 (W8) |
| D-7 | updater 气球群 ABSENT（无端点，参照同态禁用） | W8 · docs/v5-log.md:143 (W8) |
| D-8 | LightEdit 场景 absent | W8 · docs/v5-log.md:143 (W8) |
| D-9 | changed-on-disk 检查点 = 保存时（--external-write-at 钩子端到端证明） | W8 · docs/v5-log.md:143 (W8) |
| D-10 | sound 存取无 WebAudio 蜂鸣（880Hz chime 行 ABSENT） | W8 · docs/v5-log.md:143 + %TEMP%\v5w8\coverage.md:171 |
| D-11 | Console timestamps: fixed +08:00 HH:MM:SS (no Intl; same basis as W8 | W9 · %TEMP%\v5w9\coverage.md:114 |
| D-12 | Console buffer shared across threads through one Arc<Mutex> (reference: single-thread zustand); lines logged from worker threads land in real time (re | W9 · %TEMP%\v5w9\coverage.md:115 |
| D-13 | runOp success info line: remote/local jobs log it from the worker at completion (spawn_git_op) or at adopt (git_poll/notice_poll one poll later) — sam | W9 · %TEMP%\v5w9\coverage.md:120 |
| D-14 | Stash toolbar buttons share stash.rs tool_button (20x20 box/14px glyph) — IconButton small metric equivalent; disabled lane = aria_disabled + fg_faint | W9 · %TEMP%\v5w9\coverage.md:123 |
| D-15 | vcs.stash icon = expui "plus" (reference icon "stash" svg not vendored yet; glyph set join W14 icons closeout). | W9 · %TEMP%\v5w9\coverage.md:125 |
| D-16 | Auto-follow via ScrollSpec::stick_bottom (no manual scrollTop writes); detach margin = on_scroll_tail_gap_if(8.0) (reference 8px arithmetic equivalent | W9 · %TEMP%\v5w9\coverage.md:127 |
| D-17 | Stash dialogs mount as workbench cards (kit has no Dialog primitive; same pattern as W5/W8 dialogs; Enter submit via kit TextInput::on_submit, Escape  | W9 · %TEMP%\v5w9\coverage.md:129 |
| D-18 | Local-history recording ("Git stash"/"Git unstash", ide-host with_repo_recorded) not emitted — no local-history store in this shell (NOTE in engine.rs | W9 · %TEMP%\v5w9\coverage.md:131 |
| D-19 | Open-in-New-Window & row activate = open_project in the single shell window (multi-window W15). | W10 · %TEMP%\v5w10\coverage.md:123 |
| D-20 | Merge panes = keyed text rows + decision button rows (kit CodeEditor×3 / CM-merge not portable); result free-typing W14; line alignment via crate::dif | W10 · %TEMP%\v5w10\coverage.md:124 |
| D-21 | Select widgets → label button; New Worktree options render IN-CARD (kit overlay rows rect=0 headless) — same option list/order/labels. | W10 · %TEMP%\v5w10\coverage.md:125 |
| D-22 | autoApply persisted in <recents>/merge-settings.json (reference localStorage). | W10 · %TEMP%\v5w10\coverage.md:126 |
| D-23 | Compare/Settings dropdowns anchor at a fixed point (no trigger-anchor API for in-card buttons); pane context menus ABSENT (#40). | W10 · %TEMP%\v5w10\coverage.md:127 |
| D-24 | Conflicts-dialog ESC: reference Dialog closes on Escape; the shell's dismiss paths = Close button + scrim click + conclude run (kit key routing inside | W10 · %TEMP%\v5w10\coverage.md:128 |
| D-25 | localStorage → <config>/github.json | W11 · %TEMP%\v5w11\coverage.md:146 |
| D-26 | Run gh auth login 以 open_url + 气球命令文本替代终端 | W11 · %TEMP%\v5w11\coverage.md:146 |
| D-27 | gh pr list/view JSON 面替代 GraphQL：assignees/reviewers/threads/mergeable/unread 等行字段 STUB 或降级文本行（行 20/24/25/26/27/42/43/44/67/68） | W11 · %TEMP%\v5w11\coverage.md:147 |
| D-28 | Console 额外记录 gh 命令行（W9 lane 可观测） | W11 · %TEMP%\v5w11\coverage.md:148 |
| D-29 | 单根仓库（多根 vcsRemotes fan-out 保留结构未跑） | W11 · %TEMP%\v5w11\coverage.md:149 |
| D-30 | alreadyExists 检查需 REST 搜索 → 仅 noChanges/Ok 两臂实装 | W11 · %TEMP%\v5w11\coverage.md:150 |
| D-31 | draft 以 checkbox+独立钮呈现（参照为 option-button 菜单） | W11 · %TEMP%\v5w11\coverage.md:150 |
| D-32 | notLoggedIn 的 gh 原文放在 detail 行（参照只有固定句式——壳多给一行信息，NOTE） | W11 · %TEMP%\v5w11\coverage.md:151 |
| D-33 | chip-only 历史延迟 10s → 即刻入库（Recorder 语义单测保留） | W11 · %TEMP%\v5w11\coverage.md:152 |
| D-34 | chip/branch 菜单为卡内 listbox（D-21 同族，rect=0 界） | W11 · %TEMP%\v5w11\coverage.md:152 |
| D-35 | 历史按钮置于字段右侧（参照 leading-icon 变体） | W11 · %TEMP%\v5w11\coverage.md:153 |
| D-36 | classify 关键词序：gh 输出含 'gh auth login' 被 auth 优先命中 | W11 · %TEMP%\v5w11\coverage.md (W11 log 复述) + v5-log W11 |
| D-37 | state all 表达空 filter | W11 · %TEMP%\v5w11\coverage.md:154 |
| D-38 | pr checkout 为本地效应替身（refs/pull 抓取离线不可行） | W11 · %TEMP%\v5w11\coverage.md:7 |
| D-39 | tab 内容切换不保持 list 挂载 | W11 · %TEMP%\v5w11\coverage.md:150 段 |
| D-40 | create/details 的 reviewed-threads 系字段全部缺席 | W11 · %TEMP%\v5w11\coverage.md:150 段 |
| D-41 | pill 配色常量渲染（--gh-tag-*），未做 16px 胶囊底 | W11 · %TEMP%\v5w11\coverage.md:140 |
| D-42 | create 分栏 SplitGroup→单列堆叠 | W11 · %TEMP%\v5w11\coverage.md:107 |
| D-43 | direction 文本省略 owner: 前缀场景（单仓 fixture） | W11 · %TEMP%\v5w11\coverage.md:150 段 |
| D-44 | push URL 改道 bare（identity=GitHub），证明真 push 字节；真实产品走 origin | W11 · %TEMP%\v5w11\coverage.md:158 |
| D-45 | toast-parity 政策：未注册/Blocked 行 present+enabled，可见 toast 署名（=参照 console.warn 等价面） | W12 · %TEMP%\v5w12\coverage.md (D-45) |
| D-46 | lastEditLocation = nav 栈最近 file:// 位（参照为逐行 edit-mark 环） | W12 · %TEMP%\v5w12\coverage.md (D-46) |
| D-47 | 双修饰手势 Shift Shift / Ctrl Ctrl 不可表达为 rune key-down，仅 hint 列 | W12 · %TEMP%\v5w12\coverage.md (D-47) |
| D-48 | 书签为 flat place 列表 + Show 跳最近（参照 gutter marks + 弹层） | W12 · %TEMP%\v5w12\coverage.md (D-48) |
| D-49 | Escape priority: the shell's popup-close chain runs before Focus Editor (reference gates focusEditor on toolWindowFocus). | W12 · %TEMP%\v5w12\coverage.md:406 |
| D-50 | toolwindow.closeContent hides the active window (tab-level close inside a tool window = W15; reference closeContent acts on the active tab). | W12 · %TEMP%\v5w12\coverage.md:408 |
| D-51 | disabled matrix: no menu_set_disabled equivalent; the ☰ strip renders only in the project window + welcome gear; state-gating lives in dispatch (engin | W12 · %TEMP%\v5w12\coverage.md:410 |
| D-52 | Merge…/Rebase… = minimal in-card branch picker (filter + rows + real lanes); the full MergeDialog (incoming/outgoing preview, strategy row) = W14. | W12 · %TEMP%\v5w12\coverage.md:414 |
| D-53 | About = simple card (name/version/tagline); reference panel adds plugins/build info. | W12 · %TEMP%\v5w12\coverage.md:416 |
| D-54 | Ctrl+Alt+N routes vcs.newBranch (reference later-entry inline would win but the inline action is DEAD there; behaviour matches, ledger cites both rows | W12 · %TEMP%\v5w12\coverage.md:417 |
| D-55 | file.openFile opens the picked file as an editor tab — the reference's LightEdit half (windows.ts:394-397 openFiles) has no separate window on this sh | W12 · %TEMP%\v5w12\coverage.md:419 |
| D-56 | window.new / next / previous / detach / merge / tab-cycle rows are registered in the reference but need the multi-window host = W15 (Blocked, honest t | W12 · %TEMP%\v5w12\coverage.md:421 |
| D-57 | the strip's submenus (editorTabs children, Resize grandchildren) dump with real rects and are TAP-reachable; two grandchild levels in one frame don't  | W12 · %TEMP%\v5w12\coverage.md:423 |
| D-58 | Settings = 应用内卡非原生子窗（window_open_settings 无等价物） | W13 · %TEMP%\v5w13\coverage.md (D-58) |
| D-59 | no `<select>` in the kit — option groups render as inline radio rows / always-open listboxes with the reference's verbatim labels (Select = buttons.ts | W13 · %TEMP%\v5w13\coverage.md:285 |
| D-60 | search indexes English identity texts only (title path + title + group + keywords + specLabels). 1) pages.ts:84-141 also matches `tx()` translations w | W13 · %TEMP%\v5w13\coverage.md:289 |
| D-61 | file.projectStructure stays Blocked (W14) — the reference's Project Structure screen (SDKs/modules/facets) has no engine counterpart to bind; the menu | W13 · %TEMP%\v5w13\coverage.md:294 |
| D-62 | `appearance.syncWithOs` persists but has no OS channel. 1) theme.ts:204-232 listens to `matchMedia('(prefers-color-scheme: dark)')` and flips while sy | W13 · %TEMP%\v5w13\coverage.md:297 |
| D-63 | HTTP Proxy "Check connection…" has no command. 1) the reference calls the IDE proxy check (httpProxy.tsx:198-269). 2) no such command exists in `src/b | W13 · %TEMP%\v5w13\coverage.md:302 |
| D-64 | GitHub page writes `github.json`, not the settings store. 1) GithubSettingsPage.tsx persists localStorage `openidea.github.reviewDiff.v1` and applies  | W13 · %TEMP%\v5w13\coverage.md:307 |
| D-65 | Keymap CRUD deferred. 1) KeymapPage.tsx:228-284 + KeymapDialogs.tsx give the gear menu (Duplicate/Rename/Remove), Add Keyboard/Mouse Shortcut recordin | W13 · %TEMP%\v5w13\coverage.md:313 |
| D-66 | Color-scheme pages are NOTE. 1) colorScheme.tsx:1144-1358 imports/exports/deletes IDE schemes with an attribute editor + live preview over a VFS of sc | W13 · %TEMP%\v5w13\coverage.md:319 |
| D-67 | Project Trust absent. 1) project-trust/index.tsx:100-183 + the trust_* commands gate opening. 2) this engine has no trust commands (bindings.ts:21-24  | W13 · %TEMP%\v5w13\coverage.md:324 |
| D-68 | Settings export/import/read-jetbrains absent. same cause as the reference's own bindings either, g20 gaps list); Manage IDE Settings keeps the W12 toa | W13 · %TEMP%\v5w13\coverage.md:328 |
| D-69 | Git Reset Keep 模式为真（patch28 曾误报，证据纠正） | W13 · %TEMP%\v5w13\coverage.md (D-69) |
| D-70 | Smart Checkout 3-button ask deferred. 1) branchOps.ts:55-69 renders the overwrite conflict card with Smart/Force/Don't. 2) the shell's checkout lane s | W13 · %TEMP%\v5w13\coverage.md:335 |
| D-71 | Settings tree renders FULLY expanded. 1) the reference tree expands on row click (Twisty chevron, rowHeight 24). 2) the kit has no twisty affordance i | W13 · %TEMP%\v5w13\coverage.md:339 |
| D-72 | Reset-to-remote Cancel closes the Update card too. 1) remoteUi.tsx:59-77 opens the confirm OVER the update dialog; cancel returns to it. 2) the shell  | W13 · %TEMP%\v5w13\coverage.md:344 |
| D-73 | Delete Remote Branch / worktree-held branch / N-repositories confirms render WITHOUT the confirm card. the lanes exist (balloon action → push --delete | W13 · %TEMP%\v5w13\coverage.md:348 |
| D-74 | Push Rejected keeps Merge/Rebase/Cancel; 'Rebase Anyway' + the in-progress branch hint (remoteUi.tsx:848) only appear when a rebase is already running | W13 · %TEMP%\v5w13\coverage.md:354 |
| D-75 | search autofocus is proven by the dump's `focused` flag, not a pixel ring. the tree dump carries `focused/focusVisible` per element (g04: the settings | W13 · %TEMP%\v5w13\coverage.md:357 |

（W6/W7 的局部编号系内另有 D1..D13 注记，属各片自序数，不占全局号——v5-log W6/W7 偏差段。）


- **NOTE · hotfix-6（2026-12-29）闭合登记①**：D-24（Conflicts 对话框 Esc 关闭 + 叠放层只关最顶层）与 D-72（Reset 确认 Cancel 回到 Update 卡、字段保留）——已闭合于本单（hotfix-6，代码在 rune-v5 工作树待 commit：conflict.rs escape / app.rs Escape 链 / dialogs.rs upstream_from_update 三入口），取证 = docs/v5-evidence/hf6-dialogs（主跑 60/60 + before 7/7：修前 Esc 不关、Cancel 双卡全关均实锤），**架构师已复验（09:2x，60/60+before 7/7）**。
- **NOTE · hotfix-6（2026-12-29）闭合登记②**：D-73（气球 Delete Tracked Branch / 工作树占用分支 Delete / N-repositories 三张删除确认卡）——已闭合于本单（dialogs.rs delete-remote/delete-held 卡 + notify.rs 五个 verbatim 建造器 + app.rs 气球改开卡 + worktree.rs 链与 force_cancel + logview.rs Delete 门），取证同上（before：无卡直删远端分支、裸槽道 git 拒绝均为实锤），**架构师已复验（09:2x，60/60+before 7/7）**。
- 2026-12-29 更正注：hotfix-7（Changes 行 chevron 对齐/明细分隔 + 状态栏 encoding/EOL/indent 鼠标弹层；状态栏无分支徽标=参照原样自check 定案）闭合 g18 相关点击缺口；g07 idx12 口径以 CommitView.tsx:512 原文为准（Local 无勾选框）。驱动 54/54 + 5 条新测 496/496，架构师已复验（13:1x）。
- **NOTE · hotfix-8（2026-12-29）设置生效性审计**：G20 设置键全量审计完成（339 字段 pass，含渲染期快照/apply_runtime_settings/engine 侧三类读取；键级分类账存档 docs/v5-evidence/hf8-settings-live/classify.json）——21 键分类：**4 项 WIRE-NOW 已接通于本单**（showToolWindowBadges 补 apply 道同步、showToolWindowBars 门 stripe 条带=参照 frameNoLeft 语义、smallTreeIndents 树缩进 20→12 helper 三站点、vcs.limitHistory+historyLimit 仅 paths 作用域封顶），**2 项 WIRE-LATER 留置**（zoom/uiFontSize：rune 无 CSS cascade，全壳重排风险，W14 既有 Blocked 引注不变），**4 项 BACKLOG 指针**（contrastScrollbars=需 kit ScrollBarStyle 道、menuIcons=Kit MenuItem.icon 写侧封闭、showDirtyDirectories=propagate 门已通/目录聚合装饰 W14、warnCrlf=提交前检查卡子系统）+ editor.* 字体族等——全部维持 §6.3 W14/W15 候补与 g20 NOTE 伞，不新增缺口行。取证 docs/v5-evidence/hf8-settings-live（run2 **27 断言 = 26 PASS + 1 PART（B3 boot 快照全局层的诚实申报，项目层由 apply 道单测钉死）+ 0 FAIL**；run1 五 FAIL 经 lead 裁定全为 harness 断言靶错、产品零改动；回归 hf3a 55/55 同 exe；单测 +6 → **502/502**，check 0e/0w，**待架构师复验**）。
- **NOTE · hotfix-9（2026-12-29）异步任务不醒屏（release Log 永远 Loading）闭合**：壳侧 wake 道落地——任务在飞时 arm keyed 自醒（50ms→1s→5s 退避梯，drain 即 cancel、静置回零帧），crates/ 零改动；真窗 A/B release exe 对拍：旧静置 adopt@60.18s（分钟 tick 救援）/旧单次指针事件@12s→adopt@12.03s（wake-on-event 本尊）/新零输入 adopt@0.93s，静置 CPU 0.0%；harness release 套件 13/13（shop/deep/真实仓行+graph、branches、徽标、console 动作行、气球、commit 面板、无 panic），短 `--at` 的 0 行申报为**虚拟时钟墙钟饥饿**（R13 新旧双 0 相等）；单测 +7 → **509/509**，check 0e/0w，取证 docs/v5-evidence/hf9-release-wake，**待架构师复验**。
- **NOTE · hf12~hf23（2026-12-30/31 夜·体验完善收口）**：三账本（度量 107 / 交互态 56 / 编辑器态 34）+ S-1 色彩管线（用户拍板修）+ 按钮档位方案 B（用户拍板）+ 状态/焦点/菜单/语法全波落地；测试 444→573；release 全动线复跑见 docs/v5-evidence/journey-release-2（77/77）。


## 6. 未闭合清单（诚实段）

按域分组汇总 §2 的桶（机器数）；**parity 类** = 参照侧同态不可达或政策排除，**真缺类** = 本壳待做。

### 6.1 真缺类（STUB/DEFER/ABSENT，含归属片）

| 屏 | STUB | DEFER | ABSENT | 归属要点（三问登记表所在行段） |
|----|------|-------|--------|--------------------------------|
| G5 编辑器 Tab 条 | 18 |  | 22 | settings 切片（showExtension/italic 尾列）/ W15 多窗；absent 22 多为 split 并排布局族（W14 申报） |
| G6 编辑器表面 | 9 |  | 18 | gutter blame/find-in-diff → W14/W15；absent 18 = 参照侧亦 no-op 的代码态件 |
| G7 Local Changes | 11 |  | 1 | modal Commit 对话框（nonModal 偏差）→ W15；右缘标尺/拖拽 → W14/W17 |
| G8 Commit 面板 | 4 |  | 4 | push dialog 全形 → W12 已补最小卡；Accept Yours/Theirs 文案 → W10 已实体化 |
| G9 Log 三栏 | 3 | 12 | 10 | Repository chip/多根 → W14；Get-from-revision/Compare 对话框 → W17 |
| G10 Diff 视图 | 1 | 8 | 4 | 行内编辑/blame/find-in-diff/moved-block → W14；absent 4 = 多光标 IDE 件 |
| G11 Stash |  | 3 | 1 | vcs.operations popup 终账 → W14；菜单 pick rect=0 界 → kit 边界 |
| G12 Console |  |  | 1 | 剪贴板可观测性（NOTE 同 D-5）→ W15 |
| G14 冲突/进行中操作 |  | 14 | 2 | rebase 对话框族 → W11 已建；merge 自由打字/花线 → W14 |
| G15 GitHub PR | 9 | 19 | 1 | review/timeline/merge box 全族（行 56/72-91/93-94/105）→ W14；GraphQL-only 字段 9 STUB（D-27 根因） |
| G17 键位表 |  | 35 |  | 双修饰手势 hint-only（D-47）；unbound 13 = 参照亦未绑 |
| G18 状态栏 |  |  | 1 | absent 1 = inRepos 多仓复数态（D-6） |
| G19 通知系统 |  |  | 11 | updater 群（D-7）/LightEdit（D-8）/GitHub-CLI-settings 模板行 → W15/W16 |
| G20 Settings 对话框 | 4 |  |  | NOTE 34 = 子系统级顺延（D-61..D-68：projectStructure/OS 色道/proxy 检测/trust/import-export）；STUB 4 |
| **计(17 屏,机器)** | **59** | **91** | **76** |  |

### 6.2 parity 类（ABSENT-PARITY / NOTE / TOAST-PARITY / CONTEXT）

- G16 16 行 = app(macOS-only) 支（本壳画 Windows 支）；G17 13 unbound = 参照键位表未绑；G17 TOAST-PARITY 107 = 参照自身未 registerAction（actions.ts:170-175 console.warn 等价面，D-45/D-51 政策）。
- G20 NOTE 34 + G21 NOTE 8 = 子系统缺位（trust/import-export/color-scheme CRUD），全部有 D-6x 三问行。
- G17 CONTEXT 20 行 = 账本语境行（registry/format/precedence），非动作项。

### 6.3 W14/W15 候补工作项（从各片「后续」段汇总，按体量排序）

1. **W14 菜单/键位/编辑终账批次**：edit.* execCommand 桥、vcs.checkoutRevision 弹层、merge 面板自由打字/花线/F7 挂 merge 焦点、书签弹层、review/timeline/merge-box（G15 行 56/72-91）、删除确认三卡渲染（G21 D-73）、Smart Checkout 三钮（D-70）、Paths 懒加载树（D-4）、Log 多标签页 park、Rebase Anyway 分支（D-74）。
2. **W15 对话框/多窗/设置尾部**：modal Commit 全形、Zen mode、tab 级工具窗内关闭（D-50）、多窗 window.* 域、Settings keymap CRUD（D-65）、color-scheme 编辑页（D-66）、proxy check（D-63）、import/export（D-68）、trust（D-67）、LightEdit 半形（D-55）。
3. **kit 边界类（不再重试，登记项）**：overlay 菜单行 rect=0（W8/W9/W10/W11 同族，动作体全通、弹层 pick 走键盘路由）、virtual_rows 内 TextInput focusable（W4 g09）、aria-pressed setter（W2 起 label 携键替代）。

## 7. 与 V4 对比（一行表）

| 维度 | V4 | V5 |
|------|----|----|
| lib 测试 | 190 通过（本机移植后 140 passed/50 failed 红） | **444 通过 / 0 失败**（test-restored.log 原样；轨迹 28→444 十三锚） |
| Windows 证据 | 无（macOS 脚本体系，本机 31 个 t*.sh 全不可用） | **全 Windows headless**：--snap 2400×1600/2880×1800 PNG + --tree JSON + 磁盘字节/git-CLI 交叉；10 切片 results.json 1019 断言 1018 PASS |
| 清单口径 | 控件 key 级（漏 9 项可见差距） | **屏幕级 21 屏 × 1733 项**（每条 file:line 规格），逐行判定表 1423 行机器可重放 |
| 引擎面 | 自报对齐 | **机检对齐表**：130 facade vs 195 命令逐名 diff（§4） |
| 动线验收 | 无 | **用户 10 分钟动线复拍 R4 65/65**（§9 + journey 目录） |

## 8. 终验预备 checklist 打勾结果（v5-log.md:213 五条）

- [x] **1. 全 10 分钟旅程重放** — **done**。%TEMP%\v5final\journey\（journey4.py 一键复跑；results.json 65/65；evidence-run.log；repo = v5w7/repo-g01 拷贝+脏改+CLI 种 stash；fresh GITRUNE_RECENTS_DIR 每段独立；参照 recent.json mtime 2026-12-24 16:53 未动，iso 断言在 results.json）。覆盖：开仓(j01/j02)→log(j03)→diff(j04)→改文件(j05/j05b Ctrl+S 字节 83→99B)→提交(j06b README + j06c untracked Space 纳入，`git show --name-only` 逐字)→回看(j07 双新提交置顶 + Moments ago 桶)→菜单(j08)/设置(j09)/stash(j10)/状态栏 closeup(j11)。
- [x] **2. 21 屏截图墙** — **done（部分屏以 journey 复拍替代失表切片）**。%TEMP%\v5final\wall\1..21-screen.png + wall-map.md + manifest.json（每张注 provenance 与所证 items）。注：G2/G3 屏的并排 Tauri 参考图**不具备**（lessons §4.12：Windows 侧无法截参照窗口；参照面 = main 源码字段集，逐字节对账已在各片 coverage 注 src file:line）——此项与 v5-log 原句「与 Tauri 参考屏逐张并排」按口径偏差记录，非漏做。
- [x] **3. gap-master 复点** — **done**。node %TEMP%\v5final\recount.cjs：1733 分母重算 ✔；机器 1423 行逐屏 = items 全等 ✔；差 310 = W1–W3 内联（G1/G4 有计数，G2+G3=143 逐表文件已失，LEDGER-LOST 如实标记）；无重类无漏行（missing-ids 全空）。
- [x] **4. 全量三连** — **done（01:2x 补跑）**。`cargo test --workspace --no-fail-fast`（00:2x 冷编起，members=crates/*+src-tauri；**apps/desktop 为独立 workspace，不在其中**，其 444 测由 lead 亲跑背书）：ide-core 79/79、ide-cli 15/15、ide-clipboard 7/7、ide-workspace 115+22+4+18 全绿、ide-text 13+7 全绿、ide-vfs 48+10 全绿、ide-ssh 30+8(+1 ignored) 全绿、ide-host 28+6+10+1+4+1+1 全绿、ide-vcs lib 全绿 + log_shape 8/8 +（下表两组受本机 git 系统配置影响）、ide-github 4+6 全绿。**首轮 14 FAIL 全部复现为「环境项」非回归**：13 条（git_workflows×7 / repo×1 / vcs_roots×1 / vcs_shelf_roots×4）根因 = `D:\app-tools\Git\etc\gitconfig` 的 `core.autocrlf=true` 系统级配置渗入测试 seed（patch 内容读出 `root 0\r\n`、pull --rebase 遇 smudge 伪脏），**GIT_CONFIG_NOSYSTEM=1 复跑四套件 = 52/52 + 53/53(1 ignored) + 1/1 + 4/4 全绿实证**；1 条 = ide-fonts `lists_installed_families`（`assert_eq!(families(true), families(false))` 对全机字体枚举面，本机装过 Office/设计字体后 bundle≠全盘枚举，macOS 参考机绿/本机红的机器敏感断言）。crates/ 与 main 逐字节相同（`git diff main..rune-v5 -- crates/` 空），以上均为参照产品在本机的既有环境敏感项，V5 无回归。clippy -D warnings 门与 pnpm/e2e 属参照侧前端（main 线 CI），不在本壳出口口径。
- [x] **5. 主仓 git status 白名单** — **done（复核时点）**。`git -C E:\AIProjects\gitrune status --porcelain` = **空**（本轮全部写操作只落 %TEMP%\v5final\ 与本文档；5 个「假脏」文件 changes/diff/fileicons/loggraph/tree 已由 lead 以 hash-object 三方比对确证零字节差并在 5f8316c 前后处置）。无 .gitrune/ 泄漏、无 target 污染。

## 9. 结论（按 v5-lessons §1 出口标准）

1. **字段集 diff 状态**：17 屏（G5–G21）逐行判定表机器可重放，每屏行数 == gap items（1733 恒等式见 §2）；每行带类桶与证据键。4 屏（G1–G4）中 G1/G4 有内联计数（55/59、85/108），G2/G3 逐表文件丢失——**这四屏的出口标准状态 = 历史验收成立（v5-log 架构师亲验段）但逐行表不可重放**，如需严格复核需按 v5-gap-data 重跑 gen 工具链。
2. **已达「同屏信息密度对齐」判定（PASS 族为主）的屏**：G5–G14、G16–G21（各屏 PASS 族数见 §2 总量表）；其中 V4 九大漏项（Log 日期列/真图/Paths/diff 折叠/diff 计数/顶栏三下拉/树图标/编辑器工具行/refs 徽标）全部有本轮或切片 live dump 命中（journey j03 八行图元+日期列+refs a11y 名即四联证）。
3. **剩余差项与计划**：真缺合计 STUB 59 / DEFER 91 / ABSENT 76（§6.1），全部有归属片（W14/W15/W16/W17 或 kit 边界）与三问登记；parity 类（TOAST-PARITY 107+ / NOTE 42 / ABSENT-PARITY 29）不属欠账。偏差 D-1..D-75 一条不漏（§5.4）。
4. **动线**：用户 10 分钟动线在终验中原样走通并逐屏留证（R4 65/65，含 git 字节级交叉证：`git log -1` 主题、`show --name-only` 文件集、porcelain 清空、stash list 逐字、Ctrl+S 前后 83B→99B）。三轮前因（harness 行索引漂移/light 模式配色桶/refs 载体键）已记录并修正——按 §1-6「机检路径 ≠ 用户路径」，用户路径已证。
5. **终审边界**：lessons §1-7 用户截图为唯一终审。本文档 = 新 app 侧全量证据 + 参照侧源码对账；**用户并排截图核对仍是出口动作**，wall 目录 21 张即为此备料。

---

### 附：本文档数字的机器来源清单

- 屏计数/桶：`node %TEMP%\v5final\tools\extract-coverage.cjs` → tools/coverage-raw.json（读 10 份 coverage.md 全表）
- 引擎对账：`node %TEMP%\v5final\tools\engine-align.cjs` → tools/engine-align.json（读 engine.rs + src-tauri/commands/*.rs）
- 偏差总表：`node %TEMP%\v5final\tools\extract-ledger.cjs` → tools/deviations.json（读 10 份 coverage.md + docs/v5-log.md:143）
- 断言总账：同上 → tools/results-ledger.json（读 10 份 results.json）
- 复点恒等式：`node %TEMP%\v5final\recount.cjs`
- 动线：`D:\app-tools\Python\python.exe %TEMP%\v5final\journey\journey4.py`（约 11 分钟，全程 taskkill 纪律）

