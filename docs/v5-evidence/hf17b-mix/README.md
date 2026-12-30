# docs/v5-evidence/hf17b-mix · hotfix-17b rgba()/color-mix 解析 + scrim 极性 + sRGB 混色归位（2026-12-30）

Base `rune-v5` @ `9dad717`（17a 后 546 lib 基线）· worker hf17b-mix · S-1 波次第二部分（plan §4）：
`theme.rs` `parse_rgba`（rgb()/rgba() 臂，CSS Color 4 §5.4：0-255|% 通道、0-1|% alpha、clamp，srgb_decode RGB / straight alpha）
+ `parse_color_mix`（仅 `in srgb`；顶层逗号 depth-walk 拆边、单边 pct=补数、透明边 premul 归约，**无 regex 无新依赖**）
+ `pub mix_srgb`（encode→premul-lerp→decode 的字节空间混色）+ `Tokens.scrim`/`Palette::scrim = t.scrim`
（**STATE #11 关闭**：弹窗蒙纱从极性反转的 `bg_popup.alpha(0.6)` 浅色 wash 换成解析后的黑纱）
+ §4.3 三处假值（accent-soft / bg-log-current-branch / accent-hover）改走解析 token
+ app.rs welcome 两条 .mix 站点（5235/5331）改 `theme::mix_srgb`，h16 测试 RHS 改 `tok.accent_hover`（等式两侧同 token）。
diffstat：`theme.rs +348/−14` · `app.rs +11/−6`（2 files, +359/−20）。逐项 cite 表在 `docadd.txt`（与 `docs/v5-log.md` 本节同源）。

## 本目录证明的账

| 断言 | 结局 | 证据件 |
|---|---|---|
| **STATE #11 关闭：scrim = 解析黑纱，双模式双车道（dump+像素）** | **fixed** | `live/results.json`（**16 checks / 0 FAIL**）：light `#ffffff99→**#00000029**`（= rgba(0,0,0,.16) tokens.css:666）、dark `#26282c99→**#00000073**`（rgba(0,0,0,.45) :313）逐字节（`scrim_dump_{pre,post}_{d,l}`）；**像素臂** `scrim_pixel_darkening_{d,l}`：`live/{branch-d,branch-l}-{pre,post}.png` 同点 pre `#242629`→post `#121315`（dark）/ `#fcfcfd`→`#cfd0d1`（light），预期值由页面底色经 pre 臂代数反解（B=(pre−.6·fake)/(1−.6)，post=B·(1−veil)±8）——**旧白 wash 变亮、新黑纱变暗**，极性与数值同判；单测 `h17b_scrim_is_the_black_veil`（双 palette + kit wiring + 旧 fake 负断言）；state-audit 重捕 `stateaudit-results.json` `scrim_black_veil_17b`（u4 light 实测 `#00000029`==parsed token，**16/0**） |
| **rgba() 解析臂（真色缺口仅 --bg-scrim ×2）** | **fixed** | `docadd.txt` 引用表：12 条 rgba 行里 9 条是 `0 …` 开头的 shadow shorthands（:287/:289/:319/:320/:646-649/:668-669）天然不入口；`census.json` `rgba_census_tokens_css` 机器账；单测 `h17b_parse_rgba_known_pairs`（.45→`#00000073`、.16→`#00000029`、`rgb(56,113,225)`→`#3871e1ff`、百分比 `rgba(100%,50%,0%,50%)`→`#ff800080`、clamp/arity/garbage 拒收） |
| **color-mix(in srgb) 解析臂 + §4.3 假值归位（R-3 线性漂移修正）** | **fixed** | `live/results.json` 四臂 dump：branch tint dark `#1d2a4b→**#1b212c**`、light `#f6f7fd→**#eff4fd**`（tokens.css:316 8% accent over bg-app）；hover dark `#6888e2→**#4f81e2**`（:317 86/14，PNG 像素臂 `submit_hover_reprice` 判「离 spec 道更近」±）；**对照臂** `submit_rest_identical` `#3871e1ff` 不动、`overlay_stable_{d,l}`（tab 药丸 `#233558`/`#e3ebfe` + stripe `#ffffff29`/`#00000020` pre==post 逐字节 = 17a 车道零触碰，且 abf/ 道与 hf17a-srgb 同键值互认）；像素臂 `branch_tint_pixel_{d,l}`（`live/{log-d,log-l}-post.png` 左 pad `#1b212c`/`#eff4fd` ≤6）；单测 `h17b_color_mix_tokens_are_css_byte_space`（含 flame-1 `#72572e`、oklab/hsl 拒收面申报）+ `h17b_transparent_side_reduces_to_the_old_alpha_fake`（accent-soft 与旧 `.alpha(0.16)` 字节道等价——0 视觉移动机器证）+ `h17b_linear_mix_lane_drifts_from_the_token`（**全仓唯一刻意保留的 .mix** 作旧道基线：red 104 vs spec 79 = 25B 漂移反证） |
| **welcome mix_srgb 归位（无 token 断言消费者）** | **fixed** | `docadd.txt` 普查表 app.rs:5235/5331：light `#dfe9fe→#dee9fe`、dark `#263a61→#253758`（Welcome.module.css:170 70/30；h16 测试 RHS `tok.accent_hover` 两侧同式恒绿） |
| **既有波次零回归（套件重捕）** | **20/0 + 16/0** | `h16live/results.json` + `live/h17bh16results.py`（identity 重跑 **20/0**，tint 期望诚实 reprice：`la_head_row` `#f6f7fd→#eff4fd`、`lc_row_hover_pixel` `#eef0f5→#e8ecf5`=over(`#eff4fd`, black 8/255)；`lf_submit_rest_accent` `#3871e1` 对照不动）· `stateaudit-results.json` + `stateaudit/chain17b-verdict.log`（state-audit 25 场景 **16/0**；`tree_hover_pixel_pre_vs_post_identical` 双镜像同点 `#f7f7f7` 逐字节——abf/{pre,post}/f_light.png **sha 相同**（byte-identical 即判据本体，post PNG 按 hf1a 同对规则裁账，见 `_manifest.json["identical_pairs"]`）；`f_light` 树两臂同 sha 同理） |
| **闸门** | **绿** | `cargo-test-lib-final.txt` **551 passed / 0 failed**（546 基线 + 5 `h17b_*`，0 重钉；fmt 事故恢复后复跑同数）· `cargo-check-all-targets.txt` exit 0 **0e/0w** · `build-debug.txt`（17:03:20 / 141,474,816 B / sha EF0A7183…，= after.exe，`exe-info.txt`+`snapshot.txt` FIRST-ACTION before.exe 13:51:36 / 5BC800DF…）· `build-release.txt`（17b release 18:33:15 / 71,668,736 B，`--version` = 0.5.0-alpha1；14:26:37 旧镜 b3b5502e… 换装后即删）· `live/orchestrate.log`（编排轮账）· `live/{h17blive,h17bresults,h17bflights,h17bh16results,pins2,orchestrate}.py` + `stateaudit/*.py` 驱动可重放（PID 账在各 runs.json `pids`/`never_pids`：**用户窗口 4632 全程未触**） |

## fmt 事故与恢复（self-own，如实）

验证 fmt 时误用 `cargo fmt -- --check <files>`：该形态进入 **WRITE** 模式并把 theme.rs 复制成 ~64 份（app.rs 被内容等价重写）。
恢复 = 已验证副本（`fmtbase/app_mine.rs` + `fmtbase/theme_cur.rs`）+ 7 处 fmt hunk 的 node 脚本重建；**重建后全部门槛重跑**：
551/0 复跑、check 0e/0w、build（17:03:20 镜 = 事故后构建，活体三套件全部飞在这枚上）、fmt parity 复核
（root rustfmt.toml standalone `rustfmt --check` 对字节拷贝：theme mine 0 hunks == HEAD 0；app mine 29 == HEAD 29 且 hunk 内容逐字节相同 → 零新增 drift；存量噪声与 repo 基线同状，17a 同口径）。
**新规入档：NEVER `cargo fmt -- <file args>`；fmt 验证只在 temp 副本跑 standalone `rustfmt --check`。**
取证输入（fmtbase/ fmtchk/ blocks/ 大拷贝）不入库，账在 `_manifest.json["not_archived_text"]`；`blocks/b_*.txt` 编辑块调查笔记（小件）已入档。

## 裁剪口径（与 brief 的偏离，主动申报）

- brief 的「trees>300KB→status-keyed digests（sha 账）+ 判据 PNG 保留 + <3MB」三条在本批同样互相冲突
  （46 棵原始树 ~11.0MB / 46 张 PNG ~6.7MB）。沿用 hf16 `live/_digest-manifest.json` 形态 + hf17a「放宽到全部断言树」先例：
  **32 棵判据树**（被 17b/重捕结果件读取者，另含 s5/v3git 两棵无 17b 断言但超 300KB 线的场景以守规则原句；
  **全部 15 棵 >300KB 树无漏网**，账见 `_manifest.json`）
  逐棵转 compact status-keyed digest（断言键 + 有绘制/有状态元素，字段 key/role/rect/fill/borderColor/color/hover/press/focus*/radius，
  自带 `_source_sha256/_source_bytes` + dump 头 t/animating/viewport/title/pointer/warnings）；
  其余 16 棵（均 <300KB，diag 探针与 stateaudit 未断言场景）**只入 sha+bytes 账**——判据树无一漏档，非判据树省体量。
- **PNG 保 12 张**（results.json 逐条读像素的 17b 判据臂：branch ×4 / log-post ×2 / commit ×2 / abf f_light pre ×1（post=同 sha 对）/ stateaudit t3+u3a+u3b ×3——后三张为 17b 重捕的像素臂）；
  其余 34 张按 sha256+bytes 入 `_manifest.json["pngs"]` 的 pruned 账。原始件全部留在 `%TEMP%\v5h17b\`，temp 清洗前可用本目录驱动对 `_manifest.json["exe"]` 同 sha 的 exe 重放。
- **exe 一律不入档**（可重编产物）：四枚镜像 sha256+字节+mtime 全在 `_manifest.json["exe"]`（debug before 13:51:36 / debug after 17:03:20 / release 17a 14:26:37 / release 17b 18:33:15）。
- 大文本留 temp（sha 在 `_manifest.json["not_archived_text"]`）：`stateaudit/chain17b.log` 314KB 原始件（入库件为逐行裁剪的 verdict 道 `stateaudit/chain17b-verdict.log`）、
  `stateaudit/out/state-rows.json` 1.05MB 机器账（17b 判据由 results.json + 各 digest 承接）、`fmtbase/`、`fmtchk/`、各 `rec-*` 场景隔离目录（驱动自建）。
- 落点：**2.87MB / 160 件**（含本 README 与 `_manifest.json`），brief 的 <3MB 硬约束满足（含 ~0.13MB 余量）。

## 编码与保真

入库件按**原样字节复制、未转码**：`cargo-*.txt` / `build-*.txt` / `snapshot.txt` / `exe-info.txt` 为 PowerShell 重定向产物（UTF-8+BOM/CRLF）、
`live/orchestrate.log` 为 UTF-16LE+BOM、results/runs/script JSON 为 worker python 写的 UTF-8(CRLF)；
本 README、`_manifest.json`、全部 `*.tree.digest.json`、`chain17b-verdict.log` 为本次归档新生成（**LF / no BOM**）。
仓库 `core.autocrlf=true`：UTF-8 文本件的 blob 按既有纪律做 CRLF→LF 规范化（与 hf2..hf17a 各档同处理），UTF-16 件被 git 识别为 binary 逐字节不变；`_manifest.json` 的 sha256 记的是**工作树/源文件**字节。
`docadd.txt` 为 worker 交件的 UTF-8/LF 原文（入库版与 temp 件 sha 在 `_manifest.json` not_archived 对照），其空占位行「- 架构师独立复验：」在 `docs/v5-log.md` 本节由架构师行替换（本节末行）。
