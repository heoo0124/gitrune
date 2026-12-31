# hf24-editor-scroll · hotfix-2026-12-31-24 — 编辑器滚动条与滚轮（用户 P0 实报）

> 账本全文在 `docs/v5-log.md`「Hotfix 2026-12-31-24 · 编辑器滚动条与滚轮（用户实报）」节（本目录 = 其原始证据）。
> 范围：**仅 `apps/desktop/src/app.rs` +210/−0**（editor_host 唯一 CodeEditor 站点两行构建器 + `const EDITOR_SCROLL_CEILING: f32 = 1.0e7` 带引注释 + `mod tests_h24` ×5）。**零 crates/ 改动、零 kit-gated 阻塞残留**。

## 根因（一个缺失解释三症状）

kit `rune-kit-core` `code_editor/view.rs:748-761` `wrap_scroll_content`：仅当 `height` 或 `max_height` 为 Some 才建内部垂直滚动视口；`(None, None)` 早退直接返回 body。壳侧链（app.rs editor_host，原 :10022）只挂 `.grow(1.0).min_h(0.0)`，**两者皆未设 ⇒ `code-editor/scroll` 视口从未建过**。又 `surface.rs:93` 默认 `scroll_bar: EditorScrollBar::None` ⇒ 条道本就关。
一个缺失同时解释用户三症状：**滚轮死**（无滚动目标，事件被吞）、**PgDn/PgUp 光标动画面不动**（rune-runtime caret-follow 需视口，"keep the caret in its scroll viewport" selection/caret.rs:82；rune-edit `caret_motion.rs:577` 的 PageDown 本身一直是好的）、**无滚动条**（条只挂在视口上）。scroll-x 视口本存在（wrap(false)+internal_scroll 默认 true），故修复顺带点亮横向条。

## 修复（两行 + 常数）

`.max_height(EDITOR_SCROLL_CEILING)`（上限远大于任何 pane，flex shrink 把视口钉在真实高度——C-1 证 rect 被 host 夹紧、无幽灵长页）+ `.scroll_bar(true)`（`ScrollBarStyle::from_kit` overlay 条，与全应用观感一致；Windows show-mode：滚动/悬停显、静止 ~750ms 淡出）。

## 车道账（before = 用户 07:16 release 同码快照 before.exe 06:51:09 / after = 11:37:18 debug 镜）

| 车道 | 判据 | before | after |
|---|---|---|---|
| 单测 C-1 | 视口存在+夹紧 host+max_y>1000 | **RED（键不存在）** | PASS |
| 单测 C-2 | `rt.wheel`→`scroll_offset_f64` +300 & 条 opacity>0.5（hold 窗口内） | **RED** | PASS |
| 单测 C-3 | tap 聚焦+PgDn→caret focus>40 & 视口跟涨>100 | **RED** | PASS |
| 单测 C-4 | thumb 拖拽 8×18px→offset 300→1104 | **RED** | PASS |
| 单测 C-5 | 短文档 max_y≤1 且 editor 条全 opacity=0（无幽灵条） | **RED** | PASS |
| Live L0 | 编辑器子树节点 | 9 | 22 |
| Live L1/L2 | `code-editor/scroll-scroll-area/scroll` 节点 | **无** | 有 |
| Live L3/L4 | 远带 PNG 哈希 wheel 前后（带 [340,700,1370,820]） | 恒 `d676ae21…`（画面全冻） | `d676ae21…→ffbb0fc4…`（滚了） |
| Live L5/L6 | PgDn 带哈希 | 不变 | 再变 `9535de3f…` |
| Live L7/L8/L10 | `scroll-bar` 树节点 | 恒 **0 个**（所有 pre 臂） | opacity=1.0 rect[1386,82,14,776] + 边缘 ink 4352px/40col |
| Live L11 | post-w0 vs pre-w0 PNG | — | **sha 逐字节相同**（静置零视觉回归） |
| Live L12 | pre-w1 vs pre-p1 PNG | sha 相同（滚轮+翻页双输入画面全冻实证） | — |

results.json = **23 checks / 0 FAIL**；checks.json = live 11 判据原始账。

## RED 取证（修复前）

`run/cargo-test-red-h24.log` = 架构师在 HEAD 树上仅摘除两行构建器后原样重跑的过滤轮：`FAILED. 0 passed; 5 failed; … 573 filtered out`，五条全部炸在 `code-editor/scroll-scroll-area/scroll must be a mounted scroll viewport` 等视口缺失断言处（worker 首轮 RED 为控制台轮 13.46s、原始输出见 HANDOFF Turn-1d 段；本档 8.77s 轮 = 同判据复现）。摘改与还原逐字节核对（还原 sha=40FE0DDF…25FA7 == 交件树）。

## 套件与门

- `run/cargo-test-lib-baseline-573.log`：HEAD（daac03a，无修复）`cargo test --lib -j 2` **573 passed / 0 failed**（77.46s，架构师亲跑）。
- `run/cargo-test-lib-final-578.log`：交件树同命令 **578 passed / 0 failed**（96.74s，架构师亲跑；worker 两轮 56.02s/91.94s 在账）。
- `cargo check --all-targets` **0e/0w** 与 rustfmt temp-copy **57==HEAD 基线 57**（我的区域 0 新增）：判据账在 `results.json` G-check-all-targets / G-rustfmt（原始输出属构建产物级未入档，hf23 同口径）；debug 构建 after.exe 11:37:18 / 141,580,800 B 在 `_manifest.json`。

## 本目录内容

| 件 | 说明 |
|---|---|
| `HANDOFF-h24.md` | worker 交件账（recon→机制确认→RED→GREEN→live A/B 全程，含 kit file:line 与路径真相） |
| `docadd.txt` | 交卷账**原样**（其尾部空占位 `- 架构师独立复验：` 已在合并进 v5-log.md 时被复验段替换，此处保留原件） |
| `results.json` / `checks.json` / `live-run.json` | 23/0 组账 / live 11 判据原始账 / 六臂 rc+pid+tree+snap+哈希+条账（全 rc=0，own PIDs，用户窗 20748 未触） |
| `driver.py` | live A/B 主驱（fixture 自建 240 行 many.py、dark settings 种子、`--script/--tree/--at/--snap`、远带哈希+条节点判读；`reset_layout` 教训沿用 j_lib.py） |
| `trees/` | 8 棵 `--tree` 原始 dump 整档（各 ≤300KB 线故不转 digest，hf23 同口径） |
| `pngs/` | 8 张 PNG：六判据臂 + calib/calib2 校准臂。**claim 对 pre-w1.png ↔ post-w1.png**（同脚本同刻，pre 画面冻结 / post 已滚），`pngs-manifest.json` 记 sha（pre-w0==post-w0 逐字节 = L11；pre-w1==pre-p1 = L12） |
| `run/` | 三臂 script.json + 八臂 stderr（`[rc=0 pid=…]` 尾注）+ rec-* 隔离种子 + **三条 cargo 尾账**（baseline 573 / final 578 / red 5F，架构师亲跑原字节） |
| `_manifest.json` / `pngs-manifest.json` | worker 的 exe 镜账（sha 前缀+mtime+bytes）与 PNG sha 账 |
| `_files-manifest.json` | 本目录逐件 sha256+bytes 总账（原始字节入档**不转码**；manifest 自身除名） |

**未入档**（可再生/可重编）：`before.exe`/`after.exe` 两枚 ~141MB 镜（sha/mtime/bytes 在 `_manifest.json`；before=07:16 同码快照 06:51:09 未动，after=daac03a+hf24 debug 11:37:18）、`fmt/*.rs` rusttemp 副本（源可由 git daac03a+工作树复现，drift 计数在 results.json G-rustfmt）、`fixture/many.py`（driver 自建）、`__pycache__`、`repo*` fixture git 仓。

**体量申报（§裁剪口径）**：本目录 **4.62MB / 55 件**，超首页 ~1.5MB 提示线，按 hf17a/hf19/hf20/hf23 同口径申报留档——判据 PNG 8 张全留（3.44MB，其中 pre-w0==post-w0 逐字节相同故两枚皆留以坐实 L11 对照、pre-w1==pre-p1 同值坐实 L12）+ trees 8 棵各 ≤300KB 故整档不转 digest（1.30MB，同 hf23 口径）。

## 诚实申报

- 架构师（lead）独立活窗臂因 rec 状态键漂移**未走通**（如实记，v5-log hf24 节同口径）——覆盖=5 条真 Runtime 单测 + worker 六臂带哈希 live A/B + 条节点双臂。
- overlay 条行为差异两点：静止淡出（参照产品同款），非常驻轨道；轨道空白 page-jump 在真实 app 内非确定（remount 边界），交互性以 thumb 拖拽 lane 证。
- 用户临时口径（修复前）：PgDn 只动光标不滚画面（内容盲改）——换装后恢复，此条必写群报。
- 换装账与换装后 release sanity（本目录**未含** `release-sanity/`）：本批提交后由架构师换装（canonical 07:16:26 镜改名 `gitrune-desktop.0716.exe` → `cargo build --release -j 2` 新镜 → 新窗存活 ~12s 后才 taskkill 旧 pid → 删 .0716 → 单窗），换装后 sanity 取证落在 `%TEMP%\v5h24rel\`（`sanity_h24.py` + `results-release-sanity.json`，own PIDs、`never_pids:[20748]`），结果按 hf23 先例口头入账报告；如需随库留档由 lead 另起一笔换装提交（本批 staged 集合 = src + v5-log.md + evidence README + 本目录，未含换装件）。

## 复现

1. `cargo build -p gitrune-desktop`（CARGO_TARGET_DIR=E:\rust-target）得 after 镜；before 臂按 `_manifest.json` sha 验镜或 checkout daac03a 重编。
2. `python driver.py`（路径硬编码 `%TEMP%\v5h24`，fixture/rec 自建重建）→ 重写 checks.json/live-run.json/pngs。
3. `cargo test --lib -j 2` 应 **578/0**；仅摘 `.max_height`/`.scroll_bar` 两行后 `cargo test --lib h24_` 应 **5 failed**（RED）。
