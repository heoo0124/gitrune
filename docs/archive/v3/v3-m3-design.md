# rune-v3 · M3 设计契约（架构师，2026-12-17 13:00）

> M2 已完成（`docs/v3-m1-log.md` T-201…T-208，5 组全链 + 16 回归绿；81 单测）。
> 任务书 `docs/v3-mission.md` 是唯一任务定义；`docs/v3-plan.md` §M3：**「按你实际使用频率排序，不按清单顺序。候选：PR、rebase、冲突、shelf、changelist、blame、快捷键。」**
> 用户 11:48 已授权连续推进：「m2 完了 就进入 m3 。。。直到完成」。

## 1. M3 排序（按日常 git 使用频率）

| 顺序 | 任务                          | 为什么排这里                                                                            | 依赖  |
| ---- | ----------------------------- | --------------------------------------------------------------------------------------- | ----- |
| 1    | **T-301 快捷键 + 关闭 tab**   | 每天都按：⌘W 关当前 tab、⌘⇧S 全部保存、⌘0 缩放复位；Find 的 ⌘G/⇧⌘G 上/下一个匹配        | T-205 |
| 2    | **T-302 Blame**               | 读代码最常用：Tools → Blame 显示当前文件的逐行 blame（短哈希/作者/摘要）                | T-204 |
| 3    | **T-303 Stash 列表与操作**    | 切分支前必用：Git → Stash Push / Pop；底部新 tab「Stash」列出 stash 并可 Apply/Pop/Drop | T-207 |
| 4    | **T-304 Changelist**          | 多任务并行时把改动分组：`.gitrune/changelists.json` 持久化；Git tab 按列表分组显示      | T-105 |
| 5    | **T-305 冲突与未完成操作**    | 偶发但卡住就完蛋：merge/rebase 冲突文件标记、Accept Yours/Theirs、Continue/Abort        | T-207 |
| 6    | **T-306 PR 视图（尽力而为）** | 频率低且依赖外部（`gh` CLI / 网络）：有 `gh` 就列 PR，没有就明确说明                    | T-207 |
| 7    | **T-307 M3 集成验收**         | 全链真实二进制 + 回归 + 文档                                                            | 全部  |

**先做 T-301**（最便宜、最高频），之后串行 T-302 → T-303 → T-304 → T-305 → T-306 → T-307（都改 `app.rs`，不并行）。

## 2. 已核实的 API（pin `0519b5b2` / 本仓 crate，逐条 grep 过）

### 2.1 快捷键（T-301）

- `handle_command_key(s, ev)`（app.rs）已处理 `ev.is_command('s')`、`ev.is_command('f')`；`ev.is_command(c)` 匹配 `Key::Command(c)`（`crates/rune-core/src/keys.rs:476`）。`ev.mods.shift` 可区分 ⇧⌘。
- `close_doc(s, index)` 已存在（T-204）；`s.current()` 给当前文档 rel；`save_current(s)` 存当前。
- `open_find`/`step_match(s, forward)` 已存在（T-205）；`s.find_open`。
- `s.zoom` 是 `f32`（1.0 默认）。

### 2.2 Blame（T-302）

- `ide_vcs::Repo::blame(&self, path: &Path, current_text: Option<&str>, revision: Option<&str>, encoding: impl Into<TextEncoding>) -> IdeResult<Vec<BlameLine>>`（`crates/ide-vcs/src/lib.rs:836`）；`BlameLine { commit: String, author: String, time_ms: f64, summary: String }`（`lib.rs:74`，`commit` 是全 40 位哈希，截 7 位显示）；未提交行 `commit` 为全 0、`author = "Not Committed Yet"`。`TextEncoding`：`encoding_rs::UTF_8` 或 `"utf-8"`（`impl Into<TextEncoding>`，engine.rs 现有 `diff_unified` 用 `encoding_rs::UTF_8`）。`s.current()` 有 `abs: PathBuf`、`rel`、`encoding: String`。
- 引擎门面：`Engine::blame(&self, abs: &Path, text: Option<&str>, revision: Option<&str>) -> EngineResult<Vec<ide_vcs::BlameLine>>` → 调 `repo.blame(abs, text, revision, encoding_rs::UTF_8)`。
- 视图：`CentreView::{Editor, Diff}` 加 `Blame` 变体；`center_body` 顶部分支 `if s.centre == CentreView::Blame { return blame_pane(s, k) }`；`blame_pane` 用 `col().key("blame-pane")` + `view`/`rows` 列表（参考 `log_panel` 的 `log-row-<i>` 写法：`blame-row-<i>` 含 `-id`/`-author`/`-summary` 子元素，新行 `blame-row-<i>`）。`Navigate/Back` 用已有 `nav_point/apply_nav_point`（`CentreView` 加变体后 `push_nav` 前 `show_blame` 里调 `push_nav(s)`）。

### 2.3 Stash（T-303）

- `Repo::stashes(&self) -> IdeResult<Vec<Stash>>`，`Stash { index: u32, message: String, time_ms: f64 }`（`lib.rs:341`/`1012`）。
- `Repo::stash_push(&self, message: Option<&str>, include_untracked: bool, keep_index: bool) -> IdeResult<()>`（`lib.rs:1169`）；`Repo::stash_apply(&self, index: u32, pop: bool, reinstate_index: bool) -> IdeResult<()>`（`lib.rs:1174`）；`Repo::stash_drop(&self, index: u32) -> IdeResult<()>`（`lib.rs:1185`）。
- 底部面板 tab 列表是 `TabStrip::new("bottom-tabs", …).tabs([TabItem::new("git","Git"), ("commit","Commit"), ("log","Log")])` + `match s.active_bottom.as_str()`（app.rs `workbench`）→ 加 `("stash","Stash")` tab；`match` 加 `"stash" => stash_panel(s,k)`；`on_select` 加 `if id == "stash" { refresh_stash(s) }`。菜单：`Git/StashPush`（「Stash Changes」）、`Git/StashPop`（「Stash Pop」）→ 调 `stash_push_action(s)` / `stash_pop_action(s)`（写 `status_message`），`Git/StashList`?（用 tab 即可）。**t201 的菜单动作数断言（23）随新增 action 更新**。

### 2.4 Changelist（T-304）

- `ide_vcs::ChangelistState { lists: Vec<Changelist>, active: String, files: BTreeMap<String,String> }`、`Changelist { id, name, comment }`（`lib.rs:594`）；`ide_vcs::changelists::{load,save,ensure_ignored,DEFAULT_ID,DEFAULT_NAME}`（`crates/ide-vcs/src/changelists.rs`）——文件放 `<repo>/.gitrune/changelists.json`，`ensure_ignored(<repo>/.gitrune, &["/shelf/"])`（或按现有约定）；`ChangelistState::initial()`。
- UI（M3 最简可用）：Git tab 的 changes 列表上方加一行 `changelist-<id>` 分段/标签（TabStrip 或按钮），点击切换 `App.active_changelist` 过滤 `changes`（`state.files` 里未归属的文件归 active 列表）；提供「New Changelist」「Move Selected to Changelist」两个动作（菜单 `Git/NewChangelist`/`Git/MoveToChangelist`）。**工作量可控版**：先做「列表过滤 + 记忆 assignments + 持久化」；新列表名默认 `Changelist N`。

### 2.5 冲突/未完成操作（T-305）

- `Repo::operation(&self) -> IdeResult<Option<String>>`（`lib.rs:765`，返回 `Some("merge")`/`Some("rebase")` 等）；`Repo::conflict_versions(&self, path: &Path, encoding) -> IdeResult<(Option<String>, Option<String>, Option<String>)>`（`lib.rs:1486`，base/ours/theirs）；`Repo::continue_operation(&self, cancel, on_output)`、`abort_operation`、`skip_operation`（`lib.rs:1302/1311/1316`）；`Repo::stage(&[PathBuf])` 已用。
- `FileStatus` 冲突：`unstaged: Some(ChangeKind::Conflicted)`（`lib.rs:749` 注释）。
- UI：`Git/Continue`（merge/rebase 继续）、`Git/Abort`（中止）两个菜单动作（无进行中操作时 status 报「No operation in progress」）；选中冲突文件（`changes[i].unstaged == Some(Conflicted)`）时 `show_diff` 改成打开**冲突解决面板**（`conflict-pane`：`ours` / `theirs` 两栏文本元素 `conflict-ours`/`conflict-theirs` + 两个按钮 `btn-accept-ours`/`btn-accept-theirs` → 写文件为选中的一侧文本 + `engine.stage` + 刷新）。

### 2.6 PR（T-306，尽力而为）

- 不引入新 crate 依赖；调用外部 `gh` CLI：`std::process::Command::new("gh").args(["pr","list","--json","number,title,state,headRefName","--limit","20"])`，若 `gh` 不存在/未登录（非 0 退出）→ status 明说「gh CLI not available / not authenticated」，不崩。新增底部 tab「PR」或 Tools → Pull Requests… 面板 `pr-panel`（`pr-row-<i>`）。此项是 stretch：若时间/预算紧，可只做「菜单动作 + status 说明 + 单测（用假 gh 脚本 PATH 注入）」。

### 2.7 集成验收（T-307）

- `scripts/t307-m3-integration.sh`：真实二进制走 T-301…T-306 的脚本链 + 17 个回归（t102…t206 + t208）+ `cargo test --lib` 全绿；`docs/v3-m1-log.md` 追加 T-301…T-307 记录。

## 3. M3 出口

- 每条 M3 功能有：engine/app 单测（`cargo test --lib` 全绿）+ 真实二进制 `--script` 证据 + 回归 exit 0 + 日志记录 + 钉钉群进度。
- M3 完成后进入 **M4 交付**（`docs/v3-plan.md` §M4）：全新克隆可构建 → 打包 `.app` → 替换安装 → **最后**删 Tauri（`target/` 4.8 GB + 根 crate 源码在确认新 .app 可用后才删）。

## 4. 纪律（不变）

- 架构师主控：不写业务代码（tests/脚本/文档除外）；编码派 `subagent(provider="qoder", model="dfmodel")` 并把完整代码贴进任务单；子 Agent 不许改 `crates/`、`Cargo.toml`（除非任务单授权）、`main.rs`/`lib.rs`/`theme.rs`/`engine.rs`（除非授权）、别的 scripts；不许 git commit。
- 铁律：①不信「应该可以了」②只认 T1（磁盘/git/进程）与 T2（截图/元素尺寸）③跑偏即停回滚 ④**验收前不删 Tauri** ⑤改了必 commit。H1~H10 不变：不改 `crates/ide-*`；颜色只从 `tokens.css` 经 `theme.rs`（Rust 零 `#hex`/`rgb()`）；菜单原生 `rune::MenuItem`；编辑器 `rune-kit-core::CodeEditor`；rune 锁 `0519b5b2`。
