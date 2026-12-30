# docs/v5-evidence/hf18-button-band · hotfix-18 按钮档位方案 B（对话框/主操作 Large=28 分档，2026-12-30）

Base `rune-v5` @ `2518730`（17b 后 **551 lib** 基线，干净树）· worker hf18-button-band ·
裁定纸 = `docs/v5-evidence/hf15-clock-ruling/button-ruling.md` 方案 **B**（用户 2026-12-30 11:21
「按推荐」批准）。逐项 cite 表与 `docadd.txt` / `docs/v5-log.md` hf18 节同源。

## 机制（Option B：逐钮档位，不是全局覆盖）

- **新 helper** `theme::dialog_button(label)`（theme.rs +31，kit 胶车道，紧挨 DARK/COMPACT 全局带）=
  `Button::new(label).control_size(Large | Regular-if-compact)`。kit 侧 `Button::control_size` 是
  **公开逐钮 API**（vendored `controls/actions.rs:185` @ fe9b5cf），解析链
  `button_metrics(size) -> metrics.button.unwrap_or_else(ButtonMetrics::kit).get(size)`
  （`tokens/metrics.rs:288-290`），表内**本来就带**两档：`large: m(28.0, 14.0, radius.lg, 16.0)`（:83）
  / `regular: m(24.0, …)`（:82）⇒ **零 vendored 编辑、零 `metrics.button` 全局覆盖**（Option A 仍否决，
  由 `h18_no_global_override_lanes_intact` 显式钉死）、**零 `.h()` 原生量改**（避开 Option C 形态）。
- 规格依据：`Button.module.css:9` 用 `var(--h-button)` = **28**（tokens.css:266；Dialog.tsx:81 页脚、
  CommitView.tsx:1091/1106 提交钮、ReviewActions.tsx:73 gate 钮）；`[data-compact]` 收 **24**（tokens.css:1461）。
  kit `button_metrics` 同时喂 `.h(h)`（actions.rs:377 `row().h(h)`）⇒ **presented rect 即档位**，
  几何在单测与活体 dump 双侧可证。
- diffstat（提交账，`git show --stat` 同数）：**13 files, +331/−120**（app.rs 138/15 · commit 41/14 ·
  conflict 21/15 · dialogs 30/30 · github 13/9 · logview 6/6 · main 3/0 · menu 8/8 · notifview 3/3 ·
  settings 12/3 · stash 11/7 · theme 31/0 · worktree 14/10）。
  **NOTE（偏差申报）**：`diffstat.txt` 是早先一轮的旧账（13 files, **+282/−116**，含 rustfmt reflow 前
  的行数），`docadd.txt` §Artifacts 沿用了它未更新 —— 以本行与仓库实际 diff 为准。

## Census：128 个渲染态 kit Button = **109 CONVERT / 19 KEEP**（逐站，站点级）

- 机器账 `sitekeys.txt`（**128 行** file:line + label + key，`sitekeys.py` 复算）· 铺点脚本 `sweep.py`
  （**每次编辑前先扫** `.h(2x)` 固定高宿主窗口；2 处 `format!()` 动态键手工补）·
  `HANDOFF-h18.md` 逐项裁定表（✔ = 本波转换，`–` = KEEP，每行带 ref cite）。
- 代码侧复算：`theme::dialog_button(` = **109 个生产站点** + 1 处 `mod tests_h18` 用例 + 1 处 helper 定义；
  逐文件 dialogs 29 / commit 13 / conflict 14 / **github 9** / settings 3 / stash 6 / worktree 5 /
  app 15 / logview 6 / menu 7 / notifview 2 = **109** ✓。
- KEEP 站点 **19** 个 = 13 张表行（一行可含 2-3 站）：github **7**（2575/2585/2598 + 2662 + 3418 +
  3588 + 3954）· settings **6**（2321 + 2485 + 2872/2879/2886 + 2995）· app **2**（10115/10126 find-bar）·
  logview **4**（710 + 1087/1130 + 2471）= 19 ✓；`sitekeys.txt` 每文件总数（dialogs 29 · app 17 ·
  github 16 · conflict 14 · commit 13 · logview 10 · settings 9 · menu 7 · stash 6 · worktree 5 ·
  notifview 2）与之逐文件闭合。
  **NOTE（偏差申报）**：`docadd.txt`/`HANDOFF-h18.md` 的 per-file 摘要行写「github 9/**5**」（KEEP 合计
  落到 17）—— 表行内容与 sitekeys 实测均为 github KEEP **7** ⇒ KEEP 合计 **19**。**头条 109/19 成立**，
  只是那一行摘要手民之误，本节即为勘误。
- 对裁定纸预算（~60 站）的偏离**均有 ref 行号依据**：
  - github 空态/错误态 Retry·Install·Run-auth → **KEEP**（`PullRequestsToolWindow.tsx:32/43/61`
    `size="small"`=24；裁定纸把它们算在 convert 桶）· pr-details/create Retry
    （`GitHubCloneSource.tsx:53` small）· 内联选择器（`DetailsPanel.tsx:62` text-link 道）；
  - settings 页内按钮 → **KEEP**（`httpProxy.tsx:223/225` Check-connection、`vcs.tsx:121/348`
    Test/Add-pattern、`colorScheme.tsx:1259` Restore-Defaults 皆 small；裁定纸桶说 convert）；
  - merge 编辑器 error/resolved 态 → **CONVERT**（`MergeEditor.tsx:563/572/197` ref `<Button>`
    DEFAULT = 28）；
  - 余 KEEP：find-bar Replace ×2（`FindBar.tsx:584/641` small + `.h(24)` 条带宿主）、hash pills ×2
    （ride `.h(24)` 元信息行）、`log-load-newer`（`GitLog.tsx:1683` 裸 `<button>` 文本道）、
    `log-branch-popup-select`（`BranchFilterPopup.tsx:135` plain button）。

## B3 compact 对称（DONE）

`theme::COMPACT`（AtomicBool，theme.rs:335，DARK 同先例）镜像 `App::compact`；**三写点**：
`main.rs:36` 启动道种子（**`App::new` 保持 inert** —— main.rs:21 的并行单测纪律；首轮在 App::new
铺种把 compact 用例打断，已回退到真启动道）· `app.rs:4433` `ToggleCompact` · `settings.rs:1362`
`apply_runtime_settings`。helper 在 compact 下走 Regular(24) ⇒ 同一枚二进制 **28 常规 / 24 紧凑**
（tokens.css:1461 对称）：`results.json` 的 `compact__about_collapses_24` +
`symmetry__28_normal_24_compact`，单测 `h18_compact_dialog_collapses_to_24` 同钉。
KitEnv 无 compact 字段（`tokens/theme.rs:22-39` 已核），按模式 fork KitTheme 会把 chrome 缓存
二次 fork（OnceLock 只按 dark 键）⇒ 逐站车道即廉价正确解。

## 溢出宿主审计（find-bar / log 工具条 / 条带零触碰）

- `.h(24)` 家族（find-bar 条带 app.rs:~10115/10126、hash-pill 行 logview.rs:1087/1130）**只宿主 KEEP
  站点** → 未动；最强证 `keep__find-bar_whole`：d5d/d5db 两棵树 **128 键集合逐字节相同**
  （`find-replace-one/all` 仍 24，rect 逐字节同）。
- `.h(28.0)` 邻近位（dialogs.rs:1791 np-location、merge/reset/checkout 窗、app.rs merge-branch、
  logview tag/rename）属 **TextInput 字段道**，页脚是内容高的独立行 ⇒ 无裁切（dump rect 复核）。
- `merge-footer .h(38.0)`（conflict.rs:2402）：28 < 38 ✓；settings 卡固定 980×720 ✓
  （`card__settings_fixed_980x720` rect 逐字节同）。
- 回归道 `keep__main-menu-button` / `stripe-button-commit` / `stripe-button-git` / `title-bar` /
  `stripe_button_30` 五行 before==after（条带 IconButton 30 不是 Button，本就不在档位面）。

## 顺带修复：既有 THEME_LOCK 竞态（**非 hf18 引入**，在 `settings::apply` 路径内）

落点 = `settings.rs::apply_runtime_settings` 函数体第一行
（`let _theme_guard = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());`，:1352，
函数起于 :1344 + 文档注释；紧接其后的 `theme::set_mode(dark)` :1360 即被保护的全局翻动，
`set_compact` 镜像同批入锁 :1362）。症状：`tests_state_audit::sa_git_tab_active_pill_is_tab_selected`
（持锁 + set_mode(true)）读到 light token（left `#e3ebfe` vs right `#233558`）。元凶：`w13_*` 用例
经 `apply_settings` → `apply_runtime_settings` **裸翻全局 DARK**（settings.rs 此前零 THEME_LOCK 使用），
违反 theme.rs:314 自家规则；hf18 新增持锁测改变了线程调度把它暴露（**基线 551/0 早于本波**，
hf18 零新增 set_mode 调用者）。修复 = 翻全局的一方自己取锁（死锁自查：无调用方已持锁、无重入）。
轮账：run2 **553/2**（h18_compact 也红，App::new 铺种所致）→ run3 **554/1**（四条 h18 全绿，竞态仍在）
→ 加锁后 **555/0 ×2**（final / final2）+ reflow 后复跑 555/0（rerun）；run1 = 编译期 4 错原样留档。

## 本目录证明的账

| 断言 | 结局 | 证据件 |
|---|---|---|
| **对话框/主操作页脚 24→28（kit Large 道）** | **fixed** | `results.json` **35 checks / 0 FAIL**：`convert__*` ×10（commit-button / commit-push-button / about-ok / new-branch-create / new-branch-cancel / settings-ok·cancel·apply / pull-ok·cancel 全 after h=**28.0**、before h=24.0）+ `pad_width__*` ×9（w **+4** = Large padding_x 14 vs Regular 12，kit metrics.rs:82-83；唯 `commit-push-button` 走 `.shrink().min_w(0)` 截断道，判据**诚实改**为「行右缘守恒 ±2」（245.47 vs 244.39），高度行仍承载档位证明） |
| **卡片级联 +4（内容高驱动）** | **fixed** | `card__new_branch_grows` 192→**196** · `card__about_grows` 140→**144** · `card__pull_grows` 310→**314** · `card__settings_fixed_980x720` 恒定 |
| **KEEP 道逐字节不动** | **fixed** | `keep__find-bar_whole`（128 键集合相同）· `keep__find-replace-one/all` 仍 24 · `keep__set-proxy-check` · `keep__main-menu-button` / `stripe-button-commit` / `stripe-button-git` / `title-bar` / `keep__stripe_button_30` |
| **B3 compact 对称** | **fixed** | `compact__about_collapses_24`（24.0）+ `symmetry__28_normal_24_compact`（同 exe 28/24） |
| **单测 +4，重钉 0** | **绿** | `tests_h18.rs.txt`（app.rs:18124 起 `mod tests_h18` 四测真 Runtime：helper 双道解析 28/24、全工作台页脚 28、compact 收起 24、无全局覆盖钉 + 20 道几何对照）；grep 证旧套件无 kit Button 高度钉（仅有 24 的 `hf13_diff_toolbar_band_is_40` 是手搓 diff 行、`h14_compact_tab_band_is_28_and_22` 是页签药丸，皆非 kit Button）⇒ **repin 0**，裁定纸预算「≈0 单元」兑现 |
| **重钉预算（live）** | **超支申报** | 裁定纸说 ~8 份 dump；本波需 before+after 双臂 ⇒ **16 架次**（c1/c1b · c3/c3b · d2/d2b · d4/d4b · d5d/d5db · d6/d6b · d7/d7b + probe），另 round-1 的 c2/c4/c5 三架次被固定脚本取代（`live/*.script.json` + `live/*.err.txt` 留**失败模式**：evidence-action 在首轮 poll 即发，对话框已闭 → rc=2/键缺失，**双 exe 对称** ⇒ 脚本缺陷而非产品缺陷） |
| **旧归档驱动零重跑（reprice 声明）** | **成立** | `h18results.py` 只读 rect 高度/宽度；grep h16/h17b 归档驱动（h16results.py L-F、h17bh16results.py、h17bresults.py、state-audit sa_verdict/pixels）对 commit-button / new-branch-create 只断言 **fill + rect-相对像素偏移**，**无 h/abs-y 钉** ⇒ after.exe dump 上四钮 fill 仍 `#3871e1ff`（h16 #9 accent 道在 28 高逐字节稳），旧断言原样存活，无欠账（详见 `docadd.txt` §Re-pin） |
| **闸门** | **绿** | `cargo-test-lib-final.txt` **555 passed / 0 failed**（76.27s）· `cargo-test-lib-final2.txt` 555/0（74.84s）· `cargo-test-lib-rerun.txt` 555/0（72.91s，reflow 后）· 抖动原账 `cargo-test-lib-run2.txt`（553/2）/ `run3.txt`（554/1）/ `run1.txt`（编译 4 错）· `cargo-check-all-targets.txt` Finished **0e/0w** · `build-debug.txt`（after 镜 **20:14:40** / 141,476,864 B）· `rustfmt-parity-raw.txt`（temp-copy 协议：HEAD 有 18/29 文件存量 drift，本波只在编辑区施加 5 文件 reflow，touched 区**零新增** drift；**绝不**用 `cargo fmt -- --check <files>` —— hf17b 事故新规）· `diffstat.txt`（旧账，见 NOTE） |
| **双 exe 身份** | 在案 | `before-snapshot.txt`：before.exe mtime **2026-12-30 17:03:20** / 141,474,816 B / sha256 **EF0A718389EDBDC63C42CA5EC08DAE2FD3F19DC54077098FEF5EBCC364FD7A85**（FIRST ACTION 拷贝，= 17b canonical debug 镜）· `after-snapshot.txt`：after.exe mtime **2026-12-30 20:14:40** / sha256 **588843774A0A4D006EADFB1B6F32D0FF4F205BD99267B6DB87877071F498EE4C**。两枚 141MB exe **未入档**（可重编产物，本目录禁 exe） |
| **架构师独立复验** | **命中** | 亲跑 `cargo test --lib -j 2` **555/0**（20:4x 原样）；自建活窗 A/B（before.exe vs 重编镜，`%TEMP%\v5h18lead\`）：new-branch Create/Cancel h **24→28**（w +4）、卡高 192→**196**、标签行盒与 log 工具条不动——与 `results.json` rect 表逐项吻合（账在 `docs/v5-log.md` hf18 节） |

## 件清单 / 裁剪口径

- 交件与裁定：`HANDOFF-h18.md`（snapshot · kit API 核验 · 128 站逐项表 · 溢出宿主审计 · progress log
  含竞态定性）· `docadd.txt`（与 v5-log 本节同源，含上方两处 NOTE 所指旧数）·
  `sitekeys.txt` + `sitekeys.py` + `sweep.py`（普查与铺点脚本）。
- **换装后 release 实机取证（release-in-image proof）**：`results-sanity.json`（**11 checks / 0 FAIL**，
  新 release 镜 **20:58:05** 上跑真链 `stripe-button-git → git-tab-log → log-tool-new-branch`，own pid
  11772 自尽、用户新窗 20596 未触）：`new_branch_create_h_28` = `[842.81, 504.0, 71.19, **28.0**]` ·
  `new_branch_cancel_h_28` 同 28 · `new_branch_card_h_196` = `[510, 352, 420, **196**]` ·
  `scrim_light_black_veil_29` fill **`#00000029`**（17b 黑纱仍对，light 默认板）·
  `field_lane_name_28_unchanged` + `label_rows_20_unchanged`（字段道/标签行未动）·
  `toolbar_button_untouched` `[249.05, 674, 20, 20]` + `git_tab_pill_h_22`（工具条/页签道零位移）·
  `release_rects_match_debug_after`（release 与 debug 20:14:40 镜同场景 rect **逐字节等值**）·
  像素臂 `scrim_pixel_dimmed` `#cfd0d1`（= 17b light post 值）+ `create_centre_pixel_accent`
  `#3871e1`（h16 #9 accent 道在 28 高不变）；判据树键表 `live/nb-release.tree.digest.json`，
  判据图 `nb-release.png`（2880×1800 --snap，216KB）。NOTE：本臂是 **light**（默认主题），
  worker 的 c3 臂是播种 dark ⇒ fill 不同属预期，几何 rect 才是判据。
- 活体：`results.json`（**35/0** 终账）· `runs.json` / `runs2.json`（逐架次 exe 路径 + mtime + rc + pid +
  墙钟；`never_pids` 记**用户窗口 5852 全程未触**）· 驱动 `h18live.py` / `h18live2.py` /
  `h18live3.py` / `h18live4.py`（架次编排，逐轮固定）+ `h18results.py`（组账判定，可重放）。
- `live/`：25 棵 worker `--tree` + 1 棵换装后 release 树，共 **26 件**转 **status-keyed digest**（`*.tree.digest.json`；每件带
  `_source` / `_source_bytes` / `_source_sha256` / `_keys_total` / `_kept` / `_final_lane`）+
  `_digest_manifest.json`（sha 与架次配对账）+ 27 份 `*.script.json` 与 27 份非空 `*.err.txt`（含
  c4/c5 系**失败模式**取证）+ `peek.py`。口径 = v5-evidence 首页「单目录 ~1.5MB」预算 + hf16/hf17a/hf17b 先例（>300KB 树转 digest；
  本波 25 棵 raw 合计 ~5.7MB、exe 280MB 一律不入档，raw 留 `%TEMP%\v5h18\live\` 且 sha 在案，
  digest 合计 ~145KB）。同对 before/after 树 `raw_identical=false` 属**运行噪声**（滚动/动画帧位、
  时钟文本），**判据一律是 results.json 的 rect 对照**，不是树文件等值；唯 find-bar 架次
  d5d/d5db 真为逐字节同（KEEP 未动之证）。
- 本目录体量：**0.68 MB / 111 件**（含 216KB 判据 PNG；raw 树与两枚 141MB exe 未入档）。
- 换装账（`build-release.txt`）：canonical 旧镜 **18:33:15 / 71,668,736 B**（17b 批次，换装时改名
  `gitrune-desktop.1833.exe` 后即删，sha 16F376F9…）→ hf18 release 新镜 **2026-12-30 20:58:05 /
  71,668,736 B / sha 2971A0BF…**，`--version` = **0.5.0-alpha1**（`cargo build --release -j 2`，
  apps\desktop · CARGO_TARGET_DIR=E:\rust-target · GITRUNE_VERSION=0.5.0-alpha1 · 10m04s · Finished
  release，零 error 零 warning）。

## 复现

```
set CARGO_TARGET_DIR=E:\rust-target
set GITRUNE_VERSION=0.5.0-alpha1
cd E:\AIProjects\gitrune\apps\desktop
cargo build -j 2 & cargo test --lib -j 2 & cargo check --all-targets -j 2
python live\h18results.py     # 重算 35 行终账（读 %TEMP%\v5h18\live\*.tree.json）
```

驱动依赖 debug exe 的取证 CLI（`--open --size --tree --script --at --fps [--snap]`），每架次
`GITRUNE_RECENTS_DIR` 隔离（`live\rec-*/` 可重建，未入档），演示仓 `%TEMP%\v5demo\shop-h7`，
Popen 后只 taskkill 自记 PID（用户窗口 5852 未触）。

