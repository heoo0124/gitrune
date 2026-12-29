# docs/v5-evidence/hf11-timezone-leftovers · 时区族残留清账（hotfix-11，2026-12-29/30）

> 被验证树：`rune-v5` HEAD `6bfdd6d` + 工作树 **7 个 src 文件**（`apps/desktop/src/{github,log,menu,model,notify,stash,logview}.rs`）。
> 缺陷（hotfix-10 交件时申报的「同类残留」）：通知历史行 / 控制台时钟 / Local History 对话框三处仍**硬编码 `+8*3600`**（换区即错），PR 列表与 welcome Recent 的**绝对日历日走 UTC 日界**（本机 +8 时看似正确），以及最后收账的 **`logview.rs local_string`（第 7 文件）**——名字叫 local、渲染的是 UTC 帧，落在 Log 详情面板的「on …」与 committer 行。参照 `new Date(ms).toLocaleString()` / `.getHours()` / 本地历法字段。
> 修法（与 hf10 同构，禁止散点复制）：纯函数 `_at(ms, offset_secs)` 注入接缝 + live 包装一次性读 `log::local_offset_secs()`；共享日界 helper `log::local_day_at`、时钟 `log::clock_at`；`clock_at` 小时半由 `/` 改 `div_euclid`（负 epoch 在 (-1h,0) 帧内原印 `00:MM`→应 `23:MM`，由 menu 新负历缝用例逼出；**ms≥0 全部现有道逐字节不变**）。**elapsed-duration 道（分钟/小时/天-ago、Nh/Nd ago）刻意留在无偏移框架**——差值算术本就 tz-无关，参照亦不碰时区。
> 测试纪律：**零删除**。旧钉值全部转为显式偏移用例（`offset=0` = 旧 UTC 框架、`28800` = 旧硬编码原语义），runner 换区不 flake；新增 4 条 `h11_*` 缝测 + `logview::tests_view::w7_local_string_shape` 转 seam（保留原字面值 + 加 28800 跨日例）。终账 `cargo test --lib -j 2` **516 passed / 0 failed**。

## 这一目录证明了什么

| 证据 | 件 | 结论 |
|------|----|------|
| **活体 A/B 双偏移臂**（唯一变量 = `GITRUNE_TZ_OFFSET` 的值，同一枚 debug exe 23:42:56；用户窗 16636 未碰；每臂 fresh `GITRUNE_RECENTS_DIR`） | `results.json` · `h11.py` · `h11-run1.log` · `h11-run-final.log` · 八臂 `*.script.json`/`*.err.txt` | **23/23 PASS**：E1 menu Local History 行 `2026-12-29 16:03`↔`2026-12-30 00:04`（Δ=8h 且日桶随帧翻）；E2 notify 同一存储 ms 渲染 `04:00`↔`12:00`（**D-3 通知时钟偏差就此闭合**）；E3a stash 面板日期列 `Today 14:24`↔`Yesterday 22:24`（hf10 日期道活体回归）；E3b 控制台 Apply 行 `16:05:09`↔`00:05:25` |
| **logview 收账臂（本单第 7 文件，%TEMP%\v5h11b）** | `results-logview.json` · `h11b.py` · `h11b-run.log` · `lv-off0/lv-off28800.script.json`/`.err.txt` · `logview-digest.json` · `lv-off28800.png` | **4/4 PASS**（在最终 exe 00:46:39 上复跑一遍，两臂读数逐字相同），真仓 `E:\AIProjects\gitrune` 选中 `5d1b189`（其 author/committer 戳不同 ⇒ committer 行在绘）：`OFF=0` → `on 2026-12-29 11:25` / `Committed by … 2026-12-29 11:26`；`OFF=28800` → `on 2026-12-29 19:25` / `… 19:26`。两行**各翻 480 分**，逐字吻合 `git log --date=format-local`；`logview-digest.json` = 两枚 3.6MB 原始 dump 的键级逐字表（`log-msg-committer` / 「on …」text 子节点 / `log-col-date-*` + 源树 bytes/sha256） |
| **单元缝表**（github/model 尾道无 live 臂的补账） | `results-unit.json` · `h11unit.py` · `unit-run.log` | 8 条缝测全绿 + 全量 516/0：`h11_pretty_date_local_day_bucket_at_the_tail`（含「差分道在三种偏移下一字不变」负例）、`h11_relative_time_local_day_tail`、menu 负 epoch 例。真实 PR 抓取需 gh shim，沿用 `../hf3b`/`../hf10` 既有夹具口径，故尾道以缝测为准（live 可选未加） |
| **旧套件回归** | `gap3-rerun.log` · `gap3-rerun-results.json` · `hf3a-rerun.log`（原 E4c 旧预期首轮）· `hf3a-aware-rerun.log` · `hf3a-rerun-results.json` · `reg3a_h11.py` | 归档 gap3（hotfix-2）**22/22** 在 hf11 debug 镜像复跑；hf3a 条纹套件 **55/55**——首轮 1 FAIL 为 hotfix-2 时代「write-only 回默认 60」旧预期（v5-log hf4 节已申报该预期被 hotfix-4 读回升级为 74），沿用 hf5/hf8 轮 hf4-aware 副本口径（仅改 OUT + E4c 预期 74=70+4） |
| **编译/单测/clippy 终账** | `cargo-test-lib-final.txt`（a 轮）· `cargo-test-lib-7files.txt`（b 轮，含 logview 改动）· `cargo-check-final.txt` / `cargo-check-7files.txt` · `clippy.txt`（a 轮全文）· `clippy-7files-excerpt.txt` · `build-debug.txt` / `build-debug-7files.txt` | 两轮 `cargo test --lib -j 2` 均 **516 passed / 0 failed**（logview 折入是测试转换，不新增测数）；`cargo check --all-targets -j 2` **0 error / 0 warning** Finished；clippy 红仍仅既有两行 `app.rs:10929` / `diff.rs:464`（与 hf9/hf10 同口径），本单改动行号区间（logview.rs 1191–1225 / 2815–2831）零命中；debug mtime **23:42:56**（a 轮）→ **2026-12-30 00:46:39**（b 轮终态，含 logview 改动重链） |
| **worker 交件账** | `docadd.txt` | 交件原文（本节草稿 + v5-lessons §4 纪律行草稿 + 范围外残留申报：`logview.rs:1193` 与 welcome RecentList 尾道的**区域形状** M/D/YYYY vs 本端口 YYYY/M/DD） |

## exe 镜像：**未入档**（可重编产物，指纹在案）

判据全部出自 `E:\rust-target\debug\gitrune-desktop.exe`（debug；本目录规矩禁 exe，b 轮 exe 的 sha256 随重链变化故只记 mtime+bytes）：

| 镜像 | mtime | bytes | 用途 |
|------|-------|-------|------|
| `%TEMP%` 位 debug（a 轮） | 2026-12-29 23:42:56 | 141,459,968 | `h11.py` 八臂 + gap3/hf3a 回归 |
| `E:\rust-target\debug\gitrune-desktop.exe`（b 轮，`cargo build -j 2` 重链**两轮**：00:24:38 折入 logview，00:46:39 测试体转 seam 后重排 fmt 再链） | 2026-12-30 00:46:39 | 141,459,456 | `h11b.py` logview 两臂（A/B 在**最终** exe 上复跑，读数与前一轮逐字相同） |
| `E:\rust-target\release\gitrune-desktop.exe`（canonical） | 2026-12-29 22:18:26 | 71,656,960 | **用户窗 pid 16636 持有** ⇒ 本单不跑 `cargo build --release`、不换装（lead 定夺） |

## 没有的文件（诚实申报）

- **无 3.6MB 原始 tree dump**：`%TEMP%\v5h11\*.tree.json`（1.4MB）与 `%TEMP%\v5h11b\lv-off*.{tree,tree.0}.json`（4×3.6MB）属可重编产物，按 exe 同一口径不入档；逐字键值已进 `logview-digest.json`，判定原账在两份 `results*.json` 与 run log。
- **无 workspace 级 test log**：`cargo test --lib` 在仓库根会连带 `crates/ide-fonts` 的**本机字体枚举**测（`tests::lists_installed_families` 与本机已装字体集比对），与本单无关且随机器字体漂移；本目录两份 test 账均为 **`apps/desktop` 内运行**（`Running unittests src\lib.rs (…gitrune-desktop…)` → 516/0），与 lead 的 516/516 口径一致。
- **无 release 证据**：本单为纯渲染帧修复（无异步/时序面），live 取证按 hf10/hf11 同构口径走 debug 镜像；release 复跑与换装归 lead。
- **无 `spa-off28800.png` / `lh-off0.png`**：a 轮留档的 snap 帧受 1MB 上限裁掉两枚（`--snap` 只给 28800 臂出帧的原有口径），判据以 `results.json` 键级账 + `st/nt/lh-off28800.png` 三帧为准。

## 申报 / 纪律

- DST 语义沿用 hf10：偏移取**首次使用快照**（OnceLock）施加于所有瞬间；本机 Asia/Shanghai 恒定 +08 与参照全等。
- 同类扫描收账：全 src 再 grep `+8*3600` / `28800` 只剩测试显式注入与 log.rs 夹具 ⇒ 时区族残留清零。**仍范围外**（lead 定夺）：welcome RecentList 尾道的**区域形状**（`toLocaleDateString()` 的 en-US M/D/YYYY vs 本端口 `YYYY/M/DD`）属形状问题，不属日界帧家族。
- 取证纪律：Popen + taskkill **仅自记 PID**（两份 results 的 `pids`）；用户窗 pid 16636 全程未碰（`user_pids_untouched` 在案）；演示仓自建走 `-c core.autocrlf=false` + `.gitignore` 式 info/exclude；真仓 `E:\AIProjects\gitrune` **git 写 0 条**（logview 两臂只读 UI：开仓→git-tab-log→选行）；`%APPDATA%\dev.gitrune.app` 未触；编辑全走 edit/python-utf8。
- 编码：本 README 与 `logview-digest.json`、`docmerge.py` 产物为 **UTF-8 / LF / no BOM**；txt/log/json 为当轮原始字节（PowerShell `Out-File -Encoding utf8` 的 UTF-8+BOM 与 CRLF 混合，**不要转码**）。
- 复现：`python h11.py` / `python h11b.py`（默认 OUT=%TEMP%\v5h11 与 %TEMP%\v5h11b，`H11_EXE` 覆盖 exe）→ 重跑会重新 seed 演示仓，故 a 轮 `hh:mm` 随墙钟平移，**不变式**是两臂之差恰为 8h 且与 python 镜像计算逐字吻合；b 轮 `5d1b189` 的戳是历史常量，两臂读数**逐字可复现**。

## 入库位置

- 索引：`../README.md` 表格 `hf11-timezone-leftovers/` 行；过程账：`docs/v5-log.md` §「Hotfix 2026-12-29-11」（含 logview 第 7 文件收账行 + E4 行 + 架构师独立复验）；纪律：`docs/v5-lessons.md` §4-**17**。
- 归档于 2026-12-30 00:5x（「lead-verify 当场入档」纪律的第四次执行）。整目录 ~956KB / 50 件（含本 README），上限 1MB。
