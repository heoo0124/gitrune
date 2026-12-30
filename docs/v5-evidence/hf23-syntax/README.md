# hf23-syntax · hotfix-2026-12-31-23 — 语法着色接参照 `--syn-*` token 表（EDDIT #1 关闭）

> 账本全文在 `docs/v5-log.md`「Hotfix 2026-12-31-23」节（本目录 = 其原始证据）。
> 范围：仅 `apps/desktop/src/theme.rs`（+186/−3：24 条新 `--syn-*` 字段 × 双调色板，tokens.css:111-166 dark / :516-570 light；`pub syntax_theme(t, k)` 映射 kit `enum Syntax` 全部 **17 kind**，逐 kind 带参照 cite，Heading 附 weight 700；`tokens()` → 钉定模式 `tokens_for(dark)`/`build_tokens(dark)` 重构）+ `apps/desktop/src/app.rs`（+152/0：editor_host `app.rs:10022` 接缝挂 `.syntax_theme()` + `mod tests_h23` ×2）。

## 本目录内容

| 件 | 说明 |
|---|---|
| `docadd.txt` | worker 交件账（Phase 0 API 核验、token 表 30 行、映射决定、无法映射申报 55=13+8+7+26+1、活体 A/B 表、Gates）——合并时即 `v5-log.md` hf23 节正文，占位行后接架构师复验段 |
| `results.json` | 组账：**post 10/10 · pre 0/10**（20 pixel_checks，FAIL=0）+ 双 exe 镜账 + 3 条测试名 + flake 根因一句话 |
| `pixels.json` | 20 行逐臂机器账（side/palette/lane/spec/measured/note/top-3 counts/exact） |
| `pixels3.log` | 最终轮像素输出（`pixels_h23.py` 对 pre/post × c1/c2 全臂；UTF-16LE 原字节） |
| `driver.py` / `pixels_h23.py` | 主驱（双 exe × 双板，`GITRUNE_RECENTS_DIR` 隔离 rec-*）/ 像素判读（PNG mode-of-stroke-core，≥60 manhattan 离底，剔 `--bg-editor` 岛底 + dark 当前行带 #313335） |
| `live-run.json` | 四腿 rc/tree/wall（全 rc=0，4 own PIDs，用户窗 pid 10852 从未触碰——`never_touched` 口径同 hf20+） |
| `test-full-r1..r4.log` | `cargo test --lib -j 2` **573 passed / 0 failed** ×4 并行轮（61.32/64.74/61.06/64.14s，raw tail 原样） |
| `test-h23-pinned2.log` | h23 三测过滤轮 3 passed（pinned 修复后） |
| `check-all.log` / `check-final.log` | `cargo check --all-targets` 0 error / 0 warning 两轮 Finished 原账 |
| `build.log` / `build2.log` | debug 构建（after 镜 06:51:09，`GITRUNE_VERSION=a3030e5+hf23`） |
| `trees/` | 四棵 `--tree` 原始 dump 整档（各 **159,776 B ≤ 300KB 线**，同 hf15 口径不转 digest；含 `tree-row-2` 靶行与 `editor-area [286,40,1114,820]`）。语法 run 墨不在树里（PaintTextRun 属 paint 快照道），故像素判读走 `--snap` PNG |
| `pngs-claim/` | 判据 PNG 四张（pre/post × c1/c2，364/365/362/358KB）+ `pngs-claim.sha256.txt` |
| `run/` | 四臂 script.json / stderr 原样（`unknown key` 哨兵，0 命中）/ rec-* 隔离目录种子（recent.json + c2 的 settings.toml `theme="dark"`） |
| `flake/` | **flake 原账全留**：`test-run-final.log` = 首轮并行毒化原样（2 h23 FAILED，light 断言读到 dark 值）+ `test-h23-1..9` / `test-h23-serial` / `test-h23-pinned` 逐轮（含 E0277 编译残骸轮 = 取证非成绩）+ `fmt/` rustfmt temp-copy 三件（见 `fmt-note.txt`） |
| `release-sanity/` | **换装后 release sanity（addendum 批 = hf23 since 05:20）**：`results-release-sanity.json` 5 checks / 0 FAIL（R1 关键词道 release 像素 **#0033b3**、R2 number **#1750eb**——PaintTextRun 属 paint 快照不在树，走 PNG 车道；R3 git-tab 药丸 #e3ebfe；R4 new-branch 对话框钮 h=**28.0**（hf18 Large 档）+ R5 卡片挂载臂有效）+ `san-h1.png` 判据 PNG 整档（san-h2/h3 PNG 与三棵原始树转 **sha/digest**（`*.tree.digest.json`，raw sha+bytes 在 digest 头，守 3MB 线口径同 hf19/hf20）+ 三臂 script/stderr + `release-build.log`（cargo --release -j 2 rc=0 / 4m18s）+ `sanity_h23.py`（own PIDs 14400/12396/9392 全自尽，never 20748）+ `_swap-note.txt`（换装账：pid 10852 验明→改名 .0520→07:16:26 新镜 71,759,872 B / --version 0.5.0-alpha1→rel24 fresh rec 起 20748 活 ~12s→taskkill 10852→删 .0520→单窗报告）|
| `_manifest.json` | sha256+bytes 总账：75 件（含本 README，manifest 自身除名）+ exe 镜 + 4 棵 trees + release-sanity 账 + clipped 清单 |

**未入档**（可重编产物，sha 在 `_manifest.json["exe"]` 与 results.json 在案）：`before.exe` 141,574,656 B（2026-12-31 04:50:57，= hf22 终镜快照）/ `after.exe` 141,581,312 B（06:51:09）；四枚 0-byte `*.out.txt`（git 存不了空件，rc=0 在 live-run.json）；`fmt/head|post/*.rs` rustfmt 产物（源 blob 可由 git `a3030e5` + worktree 复现，ratio 原始输出在 `flake/fmt/*.raw.txt`）。**worker 无 HANDOFF**（交件账即 docadd.txt）。

## 关键口径

- **before 臂 keyword = `#522d74` 与 EDDIT 行 #1 本尊实测同值** —— 抓的是同一条 lane（`pre-c1.png` 内）。
- after **10/10 spec 逐字**：light keyword #0033b3 / number #1750eb / comment #8c8c8c / function #00627a / variable #080808；dark #cf8e6d / #2aacb8 / #7a7e85 / #56a8f5 / #bcbec4。
- Phase 0 结论：**无需改 kit、无需 fork**（`SyntaxTheme::with/with_weight` pub 构造链 + `CodeEditor::syntax_theme` pub，surface.rs:331；闭合结构体仅 `pub(super)` 字段）。
- `--syn-param` pinned-but-dead 申报（参照 parameter tag 在 kit capture 表从不触发）；Inserted/Deleted 走 `--vcs-added`/`--danger`（highlight.ts:95-96），非 `--syn-*` 家族。
- flake 修复与教训在 `v5-log.md` hf23 节 + `v5-lessons.md` §4-19（锁 + 钉定读路双保险；毒化臂即 `flake/test-run-final.log` 留档，非重跑抹账）。

## 复现

1. `cargo build -p gitrune-desktop`（CARGO_TARGET_DIR=E:\rust-target）得 after 镜；before 臂需 checkout `a3030e5` 重编或按 `_manifest.json` sha 验镜。
2. `python driver.py`（EXES 路径硬编码 `%TEMP%\v5h23\before.exe` + `E:\rust-target\debug\...`，需要时手改；rec-* 自动重建，es-demo 由 hf21/22 脚本自建在 `%TEMP%\v5demo\es-demo`）。
3. `python pixels_h23.py` 重算 20 臂；`cargo test --lib -j 2` 应 573/0。
