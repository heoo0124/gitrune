# docs/v5-evidence/hf16-state-lanes · hotfix-16 状态色道安全包（2026-12-30）

Base `rune-v5` @ `a384381`（536 lib 基线）。运行副本 `%TEMP%\v5h16\`。三名 worker：前两名会话中断（主编辑已在树内），
finisher **hf16c** 完成复核 + 焦点接线修正 + 测试 + 闸门 + 活体证据（`HANDOFF-h16.md` / `REVIEW-h16c.md` 全程在案）。

## 本目录证明的账（STATE row · 结局）

| STATE # | 面 | 结局 | 本目录证据件 |
|---|---|---|---|
| **#10** | 标题栏 Close 按压红（TitleBar.module.css:198-200 `--caption-close-pressed` #b3271a） | **fixed**：`app.rs:~6367` `.hover_fill(t.caption_close_hover)` + `.press_fill(t.caption_close_pressed)`（替换道、press 胜 hover = CSS `:active` 语义；kit 先例 caption/buttons.rs:263-264），零消费者 token 自此可观测 | 单测 `h16_caption_close_press_lane`；活体 `live/ld.tree.json`（`title-bar-close hover:1 press:1`）+ `ld.png` 按住像素 #da6d5a |
| **#6a** | log HEAD 行去底（GitLog.module.css:294-296 `.headSubject` 只加粗） | **fixed**：`logview.rs` 删除 `is_head` 的 inactive-蓝 fill 分支（修复前 row0 实测 #f5f6f7 盘） | 单测 `h16_log_head_row_paints_nothing`；活体 `live/la.tree.digest.json` HEAD 行 #f8fafe（=分支淡色，非选中道）+ `la.tree.json` 缺失说明见 §prune |
| **#6b** | 选中道焦点感知（`:242-248` `.selected` vs `.list:focus-within .selected`） | **fixed（真实接线，非半态）**：`log.rs:325` `Panel.list_focus_within` bool 声明 + Default(false) + 写 `logview.rs:524-526`（`on_focus_within_change` 真回调）+ 读 `:567` 四环闭合；复核中把死工留下的 `tx.focus("log-row-N")` 死调用（行**无** `.focusable`，`Tx::focus` 只绑可聚焦元素，el/tx/focus.rs:46-54）改为 `tx.focus("log-list", false)` | 单测 `h16_log_selected_lane_follows_list_focus`（走**点击 WRITE 道**，非手设旗标）；活体 `live/la` 焦点内 #e9f0ff ↔ `live/lb` 失焦 #f5f6f7 **双向翻转**，`lc` boot 自选中无焦点 = inactive |
| **#9** | 主 Submit 钮带（tokens.css:317 `--accent-hover` / :360 `--bg-button-primary`） | **fixed（单槽换色）**：`theme.rs:~472` `bg_icon_button_contrast` → `t.accent`、`submit_highlight` → TRANSPARENT（CSS 无渐变 → 杀光泽浸洗）、`submit_hover` → `accent.mix(fg_strong, 0.14)` 精确 86/14 | 单测 `h16_submit_palette_band_is_the_accent_ramp`；活体 `live/lf.tree.json` `commit-button` fill **#81b2f1**（旧灰 wash #c1d9f8 已死）+ `lf.png` 顶缘无梯度 |
| **#12** | commit 文件行 hover（common.module.css:58-59 `--bg-hover` 实心） | **fixed**：`commit.rs:~2007` `.hover(t.bg_tree_hover)` → `.hover(t.bg_hover)`（旧道 = 6% 白覆层，强度约半） | 单测 `h16_commit_row_hover_is_bg_hover_token`；活体 `live/le.tree.json` `commit-row-1 hover:1`，像素 #f7f7f7（诚实注记：light 模式下与旧覆层数值接近，**道证据以单测 token 等式为准**，见 results.json `le_hover_strength`） |
| **#13** | log 行 hover（GitLog.module.css:239-240 `--bg-tree-hover`） | **fixed**：`logview.rs:~567` `bg_toolbar_hover`（9% 黑，**强于规格**）→ `bg_tree_hover` | 单测 `h16_log_row_hover_is_tree_hover_token`；活体 `live/lc.tree.digest.json` 像素 #f0f2f6 ≠ 旧道 #e8e8e8 |
| **#5** | 菜单 armed → selected 蓝（Menu.module.css:29-31） | **deferred（整体跳过，无半态）**：kit `MenuItem::selected` / `MenuMetrics.selected_fill` = c.pressed 已是正确蓝（item.rs:207 / render.rs:103,191），但 shell 菜单条目分散于 menu.rs 十余处构建点且 `App` 无 armed 索引可映射（STATE#5 自记 multi-site / policy）→ 随 #7/#8 焦点政策包下一波 | 活体 `live/lg.tree.json` 19 个 menuitem **无一**进入选中蓝道（gap 有据，非未测） |

## 挂账 / 未做（随下一波）

- **welcome `caption_button`**（`app.rs:~4801`，`Route::Welcome`）：#10 只修了标题栏那枚，欢迎页第二构建点**刻意未动** → noted-deferred。
- **#5 菜单 armed 映射**（上表）+ **#7 焦点政策** + **#8 道图裁定**：用户裁定随下一波政策包处置。
- **S-1 色彩管线**（`theme.rs:137-149` `parse_hex` 存 raw/255 而 rune `Color` 是 linear-light）：**用户裁定 FIX**，走 hf17 独立波次；本波零触碰 `parse_hex`/`rgba()`/`color-mix`，所有活体预期一律按 STATE.md 的 `shift(spec hex)` 口径，故对 S-1 裁定中性。
- **按钮档位 Option B**（hf15 `button-ruling.md`，24→分档 28/24/22）：用户裁定 = Option B，**另起波次**，本波 kit 零改动。

## Gates（原样字节在案）

- `cargo test --lib -j 2` → **542 passed / 0 failed**（`cargo-test-lib-final.txt`；基线 `cargo-test-lib-baseline.txt` 536/0）。
  新增 6 条 = `apps/desktop/src/app.rs` 尾 `mod tests_h16`（17846 起）：`h16_caption_close_press_lane`、
  `h16_log_head_row_paints_nothing`、`h16_log_selected_lane_follows_list_focus`、`h16_submit_palette_band_is_the_accent_ramp`、
  `h16_commit_row_hover_is_bg_hover_token`、`h16_log_row_hover_is_tree_hover_token`（真 Runtime token 等式测，非 hex 字面）。
- **repin 零**：536 条基线原样通过、未改动任何既有测试（grep 证实旧 `theme.rs` 测试只钉 caption hex 与 fs/metrics，无老色道钉）。
- `cargo check --all-targets` → **0 error / 0 warning**（`cargo-check-final.txt`）。
- `cargo build -j 2` → debug 镜 mtime **2026-12-30 12:22:44** / 141,468,672 B（`build-debug.txt`，CARGO_TARGET_DIR=E:\rust-target）。
- 活体 `live/results.json` → **20 checks / 0 FAIL**（7 场景 la..lg，自属 pids [23844,13184,21720,13584,8940,10144,22668]，
  每场景 fresh `GITRUNE_RECENTS_DIR` = `live/rec-*`（**未入档**，可重建），目标仓 `%TEMP%\v5demo\shop-h7`；
  `runs.json` 记 exe mtime + 逐场景 rc/pid/wall；**never_touched: pid 9760**）。
- 架构师独立复验（12:4x）：542/0 原样重跑 + 自建三臂活窗复打（`%TEMP%\v5h16lead\l16.py` → a/b/c.tree.json：
  未焦选中 #f5f6f7 → 点击翻 #e9f0ff、HEAD 行仅分支底色 #f8fafe、Submit rest #81b2f1）；逐项表见 `docs/v5-log.md` 本节。

## 体量（申报）

本目录 **2.32MB / 45 件**（含本 README）：破 `docs/v5-evidence/README.md` 首页「单目录体量控制在 ~1.5MB 内」的软提示（同档 `hf13-diff-geom/` 6.9MB、`state-audit/` 3.4MB 有先例），取舍是七场景 PNG + 四棵原始树全留；dispatch 的硬约束 <3MB 满足。

## #9 单消费者诚实说明（slot repoint 安全性）

`bg_icon_button_contrast` 在 vendored kit @ fe9b5cf 的全部引用 = 声明(`kit.rs:37`) + 构造(`palette.rs:156` /
`neutral.rs:39`) + 对比测试(`contrast_tests.rs:83`) + **唯一绘制消费者 `skin.rs:96`（Submit rest fill）**
（架构师 grep 亲验）。改喂 `t.accent` 属单槽换色，无附带消费者位移；shell 侧不改 vendored 代码。
副作用申报：该 slot 名自此只被 Submit 变体消费——若将来启用 IconButton contrast 变体需重估（当前 gitrune 无该用法）。
`Kit::on` 是恒等透传（`blend_over` = None，neutral.rs:139），故 skin 探针断言可直接穿过。

## live/ 目录形态与 prune 说明（**与 brief 的偏离，主动申报**）

- brief 的裁剪线是「>600KB 转 status-keyed digest」，但七棵原始树**全都 <600KB**（151KB–391KB）——按该线一件都不裁，
  目录落到 ~3.17MB（含 1.1MB PNG）破 3MB 上限。故本档改用 **300000 B** 裁剪线：只有 `la`/`lb`/`lc`（383KB/383KB/391KB）
  转 digest，`ld`/`le`/`lf`/`lg` 原始树整档保留；PNG 七张全留（真实像素不可重编，不在裁剪范围）。落点 **2.32MB / 45 件**。
- digest 形态（hf10 `lead-verify/lead-realrepo-digest.json` 同族口径）：按 STATE 色道族筛元素
  （`log-row-*`/`log-list`/`log-branch-row-*`/`log-file-*`/`commit-row-*`/`commit-button`/`title-bar-close`/`menu*` …），
  每元素只留状态相关字段（path/key/role/rect/**fill**/borderColor/color/text/**hover**/**press**/focusable/focused/
  focusVisible/radius/cursor/disabled/expanded/truncate/label），并带原始树的 sha256 + 字节数与 dump 头
  （t/animating/viewport/pointer/warnings）。逐件账在 `live/_digest-manifest.json`。
- 原始 `la/lb/lc.tree.json` 仍可用 `live/h16live.py` 对同 mtime 的 debug 镜重放（可重编产物，同 exe 不入库的既有纪律）。
- 其余文件按原始字节入库，**未转码**：`diffstat-final.txt`、`cargo-test-lib-*.txt`、`cargo-check-final.txt`、
  `build-debug.txt`、`diff-part{1,2}.txt` 为 PowerShell 时代 UTF-16LE+BOM/CRLF 混合；`live/results.json`、
  `live/runs.json`、`live/*.script.json` 为 CRLF；`live/*.err.txt`、两个 `.py`、`patch.py`、本 README、
  `live/_digest-manifest.json`、`*.tree.digest.json` 为 LF/no-BOM。本目录新增文档一律 LF/no-BOM。
- 交件账原文：`docadd.txt`（worker 逐项表 + repin 清单 + 证据表，架构师行已由 `docs/v5-log.md` 补齐）。

