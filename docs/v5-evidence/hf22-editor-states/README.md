# hf22-editor-states · hotfix-22 证据归档（EDDIT #13 编辑器 pane-inactive 选区替身道 + #10 查找匹配场内绘制）

提交 `HEAD(rune-v5)`（本目录随该提交入库）· 基线 `6162f59` / 566 tests → **+4 → 570/0** · 2 src **+325/−10**（`app.rs +318/−10` · `theme.rs +7/0`，`git diff --numstat` 在案）。
账本正文 = `docs/v5-log.md`「## Hotfix 2026-12-31-22」节（由本目录 `docadd.txt` 合并，占位符单断言替换为架构师复验段）；交件账 = `HANDOFF-h22.md`（含 probe-run1..8 探针日志结论）。

## 两个条目

### #13 编辑器 pane-inactive 选区替身道（`- 架构师独立复验：` 空位已闭合）

- **规格**：`cm/theme.ts:179-182` — `.cm-selectionBackground` 常态走 `--editor-selection-inactive`，只有 **editor 视图**（root `.cm-focused`）聚焦才用 active 色。hf21 F-A 只接了 **window**-inactive 半（`SelectionStyle::pick(window_active)`，app.rs `editor_lanes()` 13164）；pane 失焦（点树行 / find 场抢焦）参照仍显暗蓝，我们直接**没有四边形**。
- **kit 事实（探针实证，HANDOFF「Probe findings」）**：`SelectionStyle::pick` 在 CodeEditor 走 selectable-text 车道 = `pick(window_focused)`，**从不 AND pane**；且 pane 失焦时 kit 自家 selection quad 整个不画（gate `e.focused || menu-held`，focus/query.rs:580-589）⇒ SelectionStyle 换轨**表达不了** #13。
- **落地机制（stand-in pivot，架构师核批）**：`App.editor_focus_within: BTreeMap<String,bool>`（app.rs:313）按 pane id 记账，host 写入 = `editor-host[-<pane>]` 列的 `on_focus_within_change`（app.rs:9973；非 focusable 包裹列也会随子件 focus/blur 触发，probe-run5/8）；`editor_lanes(t, pane_focused)`（13164）pane 失焦时把 SelectionStyle 双半都喂 inactive（窗口半原生车道同步变暗），`editor_stand_in(t, view_focused, sel)`（13187）在 pane 失焦且 sel 非空时产出**绘制专用** `TextHighlight(anchor..focus, --bg-editor-selection-inactive)` 走 `CodeEditor::text_highlights` —— 真实选区仍被 kit 隐藏，场里显示的是逐 token 色的替身四边形，观感 == `:not(.cm-focused)`。申报残差：替身 paint-only（无 ink 变化，本体亦 ink-None）；find 面板抢焦一帧由 #10 的 current 道补视觉。
- **回归守卫**：a1 聚焦臂 post **零替身**（live 四边形继续归 kit），#a6d2ff 像素双镜等值。

### #10 查找匹配场内绘制（EDDIT gap 本尊：find 只 step 选区，从不画 match）

- **机制**：纯函数 `find_lanes(text, opts, sel) -> Vec<(Match, bool current)>`（app.rs，交件树 13200；docadd/复验记 13195 为 parity 重排前行号——**实况为准**）+ `find_match_paint(t, lanes)`（13216）→ `TextHighlight`：plain `--bg-search-match`+`--fg-search-match`、radius 2（theme.ts:22）；current 走新 token **`--bg-search-match-current`**（theme.rs +7/0：字段 87 + parse 544 + pin 845；tokens.css:379/:708）+ ring `mix_srgb(current 60%, fg_strong 40%)` 1px（theme.ts:34）。wiring 在 `editor_host()`（~10014-10016）与 #13 同一条 `text_highlights` 链，三道（plain/current/替身）**同帧共存** = 实测行为（B-l/B-d checks）。
- **live 双板**：post b1 light `#fee6b1`×34 + current `#fcd47e`×1；post b2 dark `#ba9752`×34 + `#f2c55c`×1；pre 同臂 **fills={} 零 mark**（缺陷本尊）。

## 事故申报（两条，均已记档）

- **脚本键名表分岔**：b 系列首轮 rc=2@0.2s **不是** `--at` 拼接——`{"key":"Return"}` 在 `tooling/script.rs:379 → named_key_from_str`（只认 DOM/script 名，key_table.rs:104 dom "Enter"；`["enter","return"]` 别名表归 chord 解析器）查不到 → `unknown key Return` 整体中止。修复 = `driver_b2.py` 键名改 `Enter`，四腿一次过；a 臂同模板 rc=0 即反证。纪律入 `docs/v5-lessons.md` §4-18。
- **E0609 残骸**：`test-h22-5.log` 的 `no field tree_selection on App` 属 WIP 测陈旧字段（app.rs 调试行 19062），前序 worker 已就地改为 `editor_focus_within.get("pane1")` + `h22_paint_roles` snapshot 色读；final 树 4 条 h22_* 全绿，**production 道零改动**。原红日志留 `%TEMP%\v5h22\test-h22-*.log`（run 产品不入档，final 门 = `cargo-test-lib-final.txt`）。

## 证据与裁剪口径

- `live/results.json` **19 checks / 0 FAIL**（`verdicts.py` 组账；`runs/live-run.json`+`runs/live-b.json` 十腿 rc=0/wall，`live-run.log`/`live-post.log` 逐腿原账）。全部断言值与架构师独立复读逐字吻合：pre 五臂 6 色全 0；post a2 `#c9e3ff`×1（rect [331,106,207.39,54]）/ a3 `#1d3460`×1 / a1 零替身 / b1 `#fee6b1`×34+`#fcd47e`×1 / b2 `#ba9752`×34+`#f2c55c`×1；G2 十臂 stderr 无 `unknown key`。
- 10 棵原始 tree（155-217KB/棵）**全部转 status-keyed digest**（`live/*.tree.digest.json`）：hf22 的 mark 四边形**无 ax key**，digest 规则相应扩展 = 所有 `role=mark` 无条件留（`mark#N`）+ 编辑器/树/find/页签宿主 + focused 件；raw sha/bytes 在 `live/_digest-manifest.json`（同表含 10 张 PNG sha 账 + 两枚 exe 镜账 + rec 目录口径）。raw dumps 留 `%TEMP%\v5h22\`（run 产品，README 首页纪律禁入 docs）。
- PNG：判据五张入档（pre/post a2·a3 = 失焦 dim A/B 像素臂，post b1 = find 三道帧）；其余五张（a1×2 回归守卫等）仅 sha 账。>300KB 线按 hf17a/hf19 口径放宽到全部树 + 判据 PNG 全保，**本目录 2.29MB / 66 件**（<3MB 硬线内）。
- exe 镜：`before.sha256` = 02:00:21 canonical debug 镜快照（**UTF-16LE 原始字节留档，不转码**，同 hf15/hf19 口径；before.exe 141,552,128 B 本体不入档）；`after.sha256` = 终态 debug 镜 04:50:57 / 141,574,656 B（find_paint parity 重排后重建，**post 臂全部重跑在其上**）。
- rustfmt：`fmt/NOTE.txt`（temp-copy 协议；lead 归档时 `node cmpfmt.js` 复跑 = work 57 == head 57、**NEW 0**、theme --check exit 0）。
- 门账：`cargo-test-lib-final.txt`（**570 passed / 0 failed**, 64.73s，raw UTF-8）· `check-final.log`（`cargo check --all-targets` Finished / 0e/0w；开头 PS `NativeCommandError` 噪声 = Tee 管道产物，非失败）。
- 驱动：`live/driver_base.py`（run 编排：双镜 × 1440×900 × `--at` 虚拟秒 × `--fps 240`，fresh `GITRUNE_RECENTS_DIR=rec-<stem>`，dark 臂加 `settings.toml`）· `driver.py`（a 系列首轮）· `driver_b2.py`（Enter 修复重跑）· `driver_post.py`（终镜 post 重跑）· `verdicts.py`（组账）· `pixels.py`（像素车道）· 十臂 `*.script.json`/`*.err.txt`。**全程自有 PID、用户窗口 pid 11568 未触**。
- 换装后 release sanity（canonical release 镜 **05:20:25** / 71,723,008 B / `gitrune-desktop 0.5.0-alpha1`，账在 `build-release.txt` + manifest `exe.release-swap`）：`results-release-sanity.json` **6 checks / 0 FAIL**（S1 find plain `#fee6b1`×**34**、S2 current `#fcd47e`×1、S3 替身 `#c9e3ff`×1 同帧共存、S4 focused=['input']、S5 git-tab 药丸 `#e3ebfe` 回归、S6 tree 失焦行 `#e9eaee`（hf19 blur 道 release 镜复中））+ 判据图 `r1-release.png`（sanity-h1 帧；sanity-h2 仅 sha 账）+ `live/sanity_h22.py` + 两臂 script/err + `live/sanity-h{1,2}.tree.digest.json`。**首轮 1 FAIL = oracle 书写错误**（拿 a11y `states['selected']` 当门，本 dump 路径 states 缺位而 fill 值自始规格正确）→ 原账保留 `results-release-sanity-run1-oraclebug.json`，改 fill 门后 6/0，同 hf19/hf20 lesson 复刻。自有 pids 22112/14400 自然退出；换装窗（harness 自起 rel23 rec，pid 10852）未触（`never_pids`）。
