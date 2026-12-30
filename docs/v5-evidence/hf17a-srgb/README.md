# docs/v5-evidence/hf17a-srgb · hotfix-17a S-1 色彩管线归位（2026-12-30）

Base `rune-v5` @ `a49e6bf`（542 lib 基线）· worker hf17a-srgb · 用户已批准的 S-1 = PLAN COMMIT-1 范围：
`theme.rs::parse_hex` / `hex_of` 改走 `rune::hex` / `Color::hex()`（**sRGB decode-on-entry**），
`github.rs` 同族站点（`rgba()` / `gh_color()`）一致性修复，`logview.rs` 测试闭包改道。
**rgba()/color-mix 解析器 = 下一波 17b，本波零触碰**（边界见 §后续）。

## 本目录证明的账

| 断言 | 结局 | 证据件 |
|---|---|---|
| **S-1 关闭：spec 色按字面量绘制（逐值命中）** | **fixed** | `results.json`（20 checks / 0 FAIL，含 6 条 REL_* release 臂）+ `ab/pre`↔`ab/post` 七场景 `*.tree.digest.json` + `ab-compare.log`；关键行：light 选中 `#e9f0ff→**#d0dffe**`、light 失焦 `#f5f6f7→**#e9eaee**`、git-tab 药丸 `#f2f6ff→**#e3ebfe**`、dark 药丸 `#687e9f→#233558`、dark 选中 `#718cb2→#2a4371`、窗框 `#6c6e73→#26282c`、状态栏 `#65686c→#212326`（= theme.rs:588 钉值） |
| **caption 红（用户首报观感）走像素车道收敛** | **fixed** | `ab/{pre,post}/c_light.png`（hover 像素 `#e3725d→**#c42b1c**` 规格逐字节）+ `d_light.png`（按住 `#da6d5a→**#b3271a**`，press 胜 hover = hf16 装好的道）；release 臂同律 `ab/{rpre,rpost}/c_light.png` |
| **alpha 叠层免疫（本波唯一「不许动」面）** | **proven byte-identical** | `results.json` `overlay_stripe_fill_identical_{dark,light}` + `REL_overlay_stripe_identical`：`stripe-button-project` fill dark `#ffffff29` / light `#00000020` pre==post 逐字节；活体像素双证 `stateaudit-results.json` `tree_hover_pixel_pre_vs_post_identical`（`ab/{pre,post}/f_light.png` 同点 `#f7f7f7`==`#f7f7f7`）+ 单测 `s1_overlay_lanes_are_gamma_invariant`（dark 8 / light 9 条纯白黑覆层逐字节钉，0/1 是 decode 不动点） |
| **repin = 0（计划 enc(decode(v))==v 恒等式实战成立）** | **proven** | `cargo-test-lib-baseline.txt` 542/0 → `cargo-test-lib-final.txt` 546/0；仅 2 处**测试闭包**一行化编辑（`theme.rs:566` eq 改 encode-first、`logview.rs:2804` 改 `c.hex()`），9+3 个既有 hex 钉值原文不动；机器证明 = 新测 `s1_hex_of_reads_back_every_authored_hex`（两模式全表 `#rrggbbaa` 精确回读）。**诚实注记**：worker 收尾的 final 测试文件（此处 `cargo-test-lib-final.txt`）中断在落盘中途、只剩 PS 噪声（见该文件与 `docadd.txt`），权威 546/0 门 = 架构师 15:0x 原样重跑（`docs/v5-log.md` 本节架构师行） |
| **同族站点 + 读侧孪生** | **fixed** | `diff-hf17a.txt`（github.rs `rgba()`→`Color::srgb_u8`、`gh_color()`→`rune::hex` 优先且保留 2 位回退灰；`hex_of`→`lookup().hex()[..7]` 保住 `hex_of("accent")=="#3871e1"` 的设置页单选匹配链）；`h16live/results.json` `lf_submit_rest_accent` obs `#3871e1`（旧 shift 值 #81b2f1 已死） |
| **既有波次零回归（套件重捕）** | **20/0 + 16/0** | `h16live/results.json` + `h16results-id.log`（hf16 七场景驱动 shift()→identity 重跑 **20 checks / 0 FAIL**；`le` 行升级为道分离证明 `#ededed` vs `#f7f7f7`）· `stateaudit-results.json` + `stateaudit-verdict.log` + `stateaudit/chain.log`（state-audit 25 场景全量重捕 **16 checks / 0 FAIL**） |
| **几何旁证（无附带损伤）** | **12/13，唯一 FAIL 定性为驱动陈旧键** | `journey-j2.log`（post-fix）+ `journey-j2-pre.log`（before.exe 同样 FAIL）+ `jr/`、`jr-pre/` 两臂 dump + `j2-results.json`。取证在档：`jr/h14j2.j1.tree.digest.json` 里 `status-clock` **无 text 字段**（仅剩 rect），文本在 `status-clock-text`（`"14:25"` / pre 臂 `"14:34"`）——驱动仍读 `status-clock` 即 hf15 时钟 item 化的遗留键位，**非色彩、非产品、非回归**（双 exe 对照） |
| **闸门** | **绿** | `cargo-check-all-targets.txt` **0e/0w**；`build-debug.txt`（改后镜 13:51:36 / 141,464,064 B / sha 5BC800DF…D17E0）；`build-release.txt`（release 14:26:37 / 71,660,032 B / GITRUNE_VERSION=0.5.0-alpha1）；`before-exe-info.txt`（改前镜 FIRST-ACTION 快照 12:22:44 / 141,468,672 B / sha B9B716D8…65085）；`diffstat-final.txt` 3 files **+167/−22**（theme.rs +166/−22 · github.rs +15/−2 · logview.rs +8/−3；生产面净 +2 函数体，其余为测试与注释） |

## 后续（17b 挂账，本波刻意不做）

- **R-3 / `Color::mix` 线性域**：decode 后 `.mix()` 操作数进 LINEAR，不再等于 CSS `in srgb` 字节空间。
  本波声明行在案：`results.json` `branch_tint_r3_moves`（log HEAD 分支淡色 `#5c6573→#1d2a4b`，**预期移动**，
  spec in-srgb 值等 `mix_srgb`）+ `h16live` `la_head_row_no_selection_lane`（`#f6f7fd` = linear tint）。
  `theme.rs:486` hf16 提交带注释尾句已改写为该声明（`diff-hf17a.txt` 可见）。归位 = 17b。
- **scrim 极性（STATE #11）**：`--bg-scrim` 的 `rgba()` 未解析，popup 白纱仍为 app.rs backdrop 近似
  （`stateaudit-results.json` `scrim_unchanged_note` obs `#ffffff99`，**申报行**）。随 17b rgba() 实装。
- **`--accent-soft` / `--bg-log-current-branch` / `--accent-hover` + app.rs welcome mix** 三处 `.mix` 站点 = 17b `mix_srgb` 清单（`docadd.txt` §后续）。

## 裁剪口径（与 brief 的偏离，主动申报）

- brief 的裁剪线「>300KB 的 tree 转 status-keyed digest」+「目录 <3MB」在本批互相冲突：worker 留了 **70 棵原始 `--tree` dump（含 journey 的 `.tree.0` 中间件，共 ~15.66MB，其中 21 棵 >300KB）** 与 **57 张 PNG（~8.22MB）**；按该线只裁 21 棵，目录仍会落在 ~13MB。
  故沿用 hf16 `_digest-manifest.json` 的**形态**、把裁剪线**放宽到全部树**：每棵原始树转一件 `*.tree.digest.json`
  （compact 口径：断言涉及的具名道键 + 所有**有绘制**（fill/borderColor/color 非透明）或带 hover/press/focus 的元素，
  字段留 fill/borderColor/color/hover/press/text/rect/focus/label + dump 头 t/animating/viewport/title/warnings），
  每件 digest 自带 `_source_bytes` + `_source_sha256`，逐件账在 `_manifest.json["trees"]`。
  原始树与其余 PNG 全部留在 `%TEMP%\v5h17a\`（未删），且可用本目录驱动对 `_manifest.json["exe"]` 里同 sha 的 exe 重放。
- PNG 保 15 张（`results.json` / `stateaudit-verdict.log` / `h16results-id.log` 逐条读像素的那些：
  `ab/{pre,post}/{c_light,d_light,e_dark,f_light}.png`、`ab/{rpre,rpost}/c_light.png`、`h16live/le.png`、
  `stateaudit/out/{t3,u3a,u3b,u4}.png`）；其余 42 张按 sha256+bytes 入 `_manifest.json["pngs"]` 的 pruned 账。
  注：`stateaudit/out/{v1tab,u7}.png`、`{v5nav,s10}.png`、`stateaudit/outpost/pstripe.png`↔`stateaudit/out/v2stripe.png`
  三对**字节相同**（sha 在账），裁掉无损。
- 未入库的大文本件（sha256 记在 `_manifest.json["not_archived_text"]`，原样留在 temp）：
  `cargo-clippy-baseline.txt` / `cargo-clippy-final.txt`（两轮 171 条既有告警**集合逐行等值**，差异只有 github.rs 告警行号 3238/4123→3249/4134 的插入位移位，`CLIPPY_EXIT=101` 系 apps/desktop 独立 workspace 的 HEAD 既有债，与 hf16 同口径；本波闸门口径是 `check --all-targets` 0e/0w）、
  `cargo-fmt-baseline.txt`（HEAD 本非 rustfmt-clean 的存量噪声，口径见 `docadd.txt` fmt 行）、
  `stateaudit/digest_out.txt`（592KB 机器账，其车道内容由 `stateaudit/out/state-rows-lane-keyed.json` 承接——同一次捕获，按「有绘制或有状态」过滤 2869→359 行，源文件 sha 在该件头注里）。
- **exe 一律不入档**（可重编产物）：四枚镜像（before.exe 141,468,672 B、before-release.exe 71,669,760 B、改后 debug、改后 release）的 sha256+字节+mtime 全在 `_manifest.json["exe"]` 与 `results.json` / `build-*.txt` / `before-exe-info.txt` 在案。`before.exe` 141MB 留在 `%TEMP%\v5h17a\`，**temp 清洗后即失**，届时按 sha 从 `a49e6bf` 重编复现。
- 落点：**2.68MB / 296 件**（295 件证据 + `_manifest.json`，含本 README 在内计入 sha256 账），brief 的 <3MB 硬约束满足。

## 编码与保真

入库件按**原样字节复制、未转码**：`cargo-*.txt` / `build-*.txt` / `ab-*.log` / `*-j2.log` 为 PowerShell 重定向产物（UTF-8+BOM/CRLF 为主，9 件为 UTF-16LE+BOM）；
`results.json` / `stateaudit-results.json` / `h16live/results.json` / `*/runs.json` / `*.script.json` 为 worker python 写的 UTF-8（CRLF）；
本 README、`_manifest.json`、全部 `*.tree.digest.json`、`state-rows-lane-keyed.json` 为本次归档新生成（**LF / no BOM**）。
注：仓库 `core.autocrlf=true`，故 UTF-8 文本件的 **blob 按既有纪律做了 CRLF→LF 规范化**（与 hf2..hf16 各档同处理，`git add` 时的 LF-will-be-replaced 提示即此；UTF-16 件被 git 识别为 binary，blob 逐字节不变），Windows 检出复原 CRLF；`_manifest.json` 的 sha256 记的是**工作树/源文件**字节（对 `%TEMP%\v5h17a` 原件与本机工作树成立）。
驱动 `.py` 均为 ASCII/UTF-8 原文（`journey_j2_id.py` 内含中文断言标签，未改字节）。

## 交件账原文

`HANDOFF-h17a.md`（worker 过程账 + 一次自伤事故申报：build 命令 `$(...)` 笔误拉起 13:51 新 exe 窗口 pid 2864，即杀；
用户窗口 **pid 13004 全程未触**，四份 `ab/*/runs.json` 的 `never_pids` 字段在案）·
`docadd.txt`（逐项 cite 表 + repin 预算 + 活体 A/B 表 + 证据表；架构师行见 `docs/v5-log.md` 本节末尾）·
`final_check.py`（worker 收尾清点件，其 want 表可当原始目录索引读）。
