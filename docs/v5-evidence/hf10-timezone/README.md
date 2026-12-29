# docs/v5-evidence/hf10-timezone · 日期桶与时分改走系统本地时区（hotfix-10，2026-12-29）

> 被验证提交 `5a8a2ce`：`apps/desktop/src/{log,app}.rs` +175/−28（含测试），树内其余文件零改动。
> 缺陷（journey-rel 复核实测）：本机 UTC+8，19:44 本地提交的 Log 日期列渲染 **Today 11:44**——小时整整少 8。参照 `src/platform/dateFormat.ts:78-91` 按**本地日**分 Today/Yesterday 并渲染**本地** HH:mm，参照无此偏差。
> 根因两处各错一半：①log.rs `format_timestamp` 的 day() 与 `clock_of` 全程走 epoch（UTC 日界 + UTC 时分）；②W8 状态栏 `clock_hhmm` 另一路**硬编码 +8\*3600**（V4 S6-1 约定）——机器恰为 +8 时看似正确，与时分根因不同源。
> 修法：log.rs `local_offset_secs()`（OnceLock 一次解析：`GITRUNE_TZ_OFFSET` 秒，harness hook，±14h 界内 → `rune::LocalTime::at(now).offset` → OS 无解落 0/UTC 并 NOTE，**无硬编码区兜底**）；`format_timestamp_at / clock_at / date_range_label_at(ms, now, offset)` 偏移注入纯函数（w7 既有断言经 offset=0 显式钉回）；app.rs 状态钟改走 `log::clock_of(epoch_ms())` 与日志列同源。

## 这一目录证明了什么

| 证据 | 件 | 结论 |
|------|----|------|
| **A/B 双镜像同仓对照**（唯一变量=二进制） | `results.json` · `h10.py` · `h10-run1.log` · `h10-run-final.log` · `ab-trees-digest.json` · 四枚 `*.script.json`/`*.err.txt` | **17/17 PASS**：同一 seeded 演示仓（锚点提交 author 时间回拨 100min 逼出 Today 桶）跑 before.exe / rel.exe 两臂——row-1 锚点 `Today 12:21`（旧镜像 = UTC 小时，bug 坐实）→ `Today 20:21`（新镜像 = python now(tz=+08)−100min，本机墙钟）；row-0 `Moments ago` 两臂不变（差分道 offset 不变，修复不误伤）；状态钟两臂皆本地 HH:mm（22:01 / 22:02，无 +8 跳变）；GX 三针：零 panic、用户窗 pid 21796 不在自记 PID 表、跑完仓内仍 2 提交且 porcelain 干净。`ab-trees-digest.json` = 两枚原始 dump 的 stage-trees 式逐字键表（log-col-date / log-subject / 明细区 + 源树 bytes/sha256） |
| **TZ hook 覆盖矩阵**（值驱动，非路径驱动） | `results-hook.json` · `h10b.py` · `h10b-run.log` · `h10b-run-final.log` · `hook-arms-digest.json` · 四枚 `htz0/htz-5h/htz14h/hdbg.script.json` 与同名 `*.err.txt` | **5/5 PASS**：**同一枚修复后 exe** 只换 `GITRUNE_TZ_OFFSET` 的值就原样复现修复前行为——`0`→`Today 12:23`、`-18000`→`Today 07:23`、`50400`→`Today 02:23`（跨日界两个方向），加 debug 镜像（21:52:05）默认道 `Today 20:23` + 状态钟本地 HH:mm。⇒ 驱动日期桶的是**偏移值**而不是「修过的代码路径」，也证明 hook 与产品道同一条 |
| **旧套件回归** | `gap3-rerun-results.json` · `gap3-rerun.log` · `gap3-rerun-final.log` · `gap3-a1.png` · `gap3-a2.png` | **22/22 PASS**：归档的 gap3（hotfix-2 分隔条）套件在 rel.exe 上整轮复跑，`TOTAL 22 checks, 0 FAIL`——钉固定时钟的单元道与活体 dump 不受日期桶移动影响（含 a11y splitter role、跨进程 layout 读回 left=360）。两张 png = 最终轮 a1/a2 帧（工作台 + Git 窗 Log 页带日期列在位）；本目录**唯一**截图，因为 hf10 的 A/B 两臂本身走 `--tree` 取证、未出 `--snap` 帧 |
| **编译/单测终账** | `cargo-test-lib-final.txt` · `cargo-check-final.txt` · `cargo-check-all.txt` · `clippy2.txt` · `build-debug2.txt` · `build-release.txt` · `build-release2.txt` | `cargo test --lib -j 2` **512 passed / 0 failed**（509 基线 + 3 条新增 `log::tests::h10_clock_at_wraps_across_utc_days` / `h10_live_offset_is_sane_and_cached` / `h10_local_zone_buckets_and_clock`）；`cargo check --all-targets -j 2` 0 error 0 warning Finished；`build-release{,2}.txt` 是当轮 canonical release 镜像被**用户窗口**锁死、只在最后拷贝步 `os error 5` 失败的原始留档（新链产物自 `build/…/out` 取证的来由）。`clippy2.txt` 全文 12.5KB 入档（<200KB 门槛，未裁尾）：其 2 处 `-D warnings` 红 = `app.rs:10929`（`index <= 0` 恒真）与 `diff.rs:464`（`ta[i].0 == ta[i].0` 同式相等），**逐字核实在 `5a8a2ce~1` 即为既有行**（hf10 对 app.rs 只动 @@2226 与 tests_w8 两段），与 v5-log hf9 gates 行「clippy 既有行」同一口径——本目录留档不等于该两行已修 |
| **架构师独立复验（真实仓，非演示仓）** | `lead-verify/tzab.py` · `lead-verify/tzdef.json` · `lead-verify/lead-realrepo-digest.json` | 修复后镜像直接 `--open E:/AIProjects/gitrune --fps 240 --at 16`：Today/Yesterday 桶 **8/8 逐字吻合** `git log --date=format-local`（`Today 19:25 / 16:08 / 13:27 / 09:24 / 02:36 / 02:12 / 00:31` + `Yesterday 23:19`），状态钟 22:07 本地，脚本自判 `VERDICT: HF10 OK real-repo (wall-clock buckets)`。旧 UTC 道同批行应读 11:2x/08:0x。原始 3.4MB 树属可重编产物**未入档**（与 exe 同一口径），留 stage-trees 式裁剪摘要：全 289 个 log 行键族计数 + 逐字首 24 行 + 源树 bytes/sha |
| **worker 交件账** | `docadd.txt` | 当轮交件原文（v5-log 本节草稿 + v5-lessons 纪律行草稿 + 同类残留派单清单：`menu.rs:1744` history_time、`notify.rs:585` store 时间标签、`stash.rs:171` mtime 标签仍 +8 硬编码；`github.rs:568` pretty_date / `model.rs:243` relative_time 的绝对日期道走 UTC 日） |

## exe 镜像：**未入档**（可重编产物，指纹在案）

两枚 ~71.7MB 镜像留在 %TEMP%（本目录规矩：禁 exe），重建路径 = checkout `5a8a2ce~1` / `5a8a2ce` 后 `cargo build --release -p gitrune-desktop`（CARGO_TARGET_DIR=E:\rust-target）：

| 镜像 | mtime | bytes | sha256（全样） |
|------|-------|-------|----------------|
| `%TEMP%\v5h10\before.exe` = 修复前 = canonical release 19:02 的副本（A/B 的 before 臂） | 2026-12-29 19:02:44 | 71653376 | `55257e7561339985a8080caadb85b6fccf9b7bc5ade75773614b97233403bfed` |
| `%TEMP%\v5h10\rel.exe` = 修复后 = release 新链 `out\gitrune_desktop.exe` 的副本（A/B 的 after 臂 + lead 真仓臂） | 2026-12-29 21:59:06 | 71656960 | `60ba13811461a7a876bfa385caad1011220a122028392c908c1e6ced5aba5487` |
| `E:\rust-target\release\gitrune-desktop.exe`（canonical 位，取证轮未动；**22:18:26 已换装**一枚新链） | 2026-12-29 22:18:26 | 71656960 | `b45278755697b399fd321d1623e5ec77009a908332afff887656c84615ff5f79` |

mtime/来由同时记在 `results.json` 的 `abi` / `builds` 段（before 19:02:44、after 21:59:06、canonical「被用户窗 pid 21796 锁住 → cargo 无法替换」、fresh_link 的 out 路径与 `copied_to`）。rel.exe 与 canonical 换装件同尺寸不同 sha（重跑链接器），A/B 判定只依赖前两枚。

## 没有的文件（诚实申报）

- **无 wake-\*/cpu-\*  json**：醒屏/静置 CPU 取证属 hotfix-9（见 `../hf9-release-wake/`），本热修不涉及帧唤醒。
- **无 `--snap` 帧**：A/B 两臂只用 `--tree`（键级判据，见上）。
- **无四枚 hook 原始树与两枚 A/B 原始树**：`%TEMP%\v5h10\{before,after,htz0,htz-5h,htz14h,hdbg}.tree.json`（各 374KB，合计 2.2MB）为可重编 dump，按 exe 同一口径不入档；其逐字键值已进 `ab-trees-digest.json` / `hook-arms-digest.json`，判定原账在 `results*.json` 与两份 run log。
- **无 `*.tree.0.json` 影子**（同一轮 `--tree-at` 的第二采样点），同理留 %TEMP%。

## 申报 / 纪律

- DST 语义申报：偏移取**首次使用快照**（OnceLock）施加于所有瞬间——运行中改时区/DST 规则、以及日切换午夜前后一小时内提交的历史 DST 归属，不按提交日重解析（`rune::LocalTime` 本身逐瞬间，需要时可低成本改）；本机 Asia/Shanghai 恒定 +08，与参照全等。参照 `dateRangeLabel` 的 getFullYear/getMonth/getDate 同样是本地日。
- 取证纪律：Popen + taskkill **仅自记 PID**（A/B 轮 18104/7848，hook 轮 23780/7160/23176/22800，均记在 results\*.json `pids`）；用户窗 pid 21796 全程未碰（`user_pids_untouched` 在案）；演示仓 `git init` 自建、autocrlf=false、`.gitrune/` 走 info/exclude；真仓 `E:/AIProjects/gitrune` **git 写 0 条**；参照 `%APPDATA%\dev.gitrune.app` 未触；编辑全走 edit/python-utf8。
- 编码：run log / txt 均为当轮原始字节（UTF-8 LF 无 BOM），`results.json`、`results-hook.json`、`gap3-rerun-results.json` 为 worker 原样账（含 CRLF 与尾随空格），工作区一律**不要转码**。注意本仓 `core.autocrlf=true` 且无 `.gitattributes`，故 index 里文本类按 git 口径存为 LF（checkout 时还原 CRLF）——与已入库的 hf9 行同状态；本 README 与两份 digest 为 UTF-8 LF 无 BOM。
- 复现：`python h10.py` / `python h10b.py`（默认 OUT=%TEMP%\v5h10，可 `H10_OUT` 改道；依赖同目录 before.exe / rel.exe，缺即按上表重建）→ 重跑会重新 seed 演示仓，故 `hh:mm` 随墙钟平移，**不变式**是 before = 本地−8h（UTC 小时）而 after = 本地小时。

## 入库位置

- 索引：`../README.md` 表格 `hf10-timezone/` 行；过程账：`docs/v5-log.md` §「Hotfix 2026-12-29-10」；纪律：`docs/v5-lessons.md` §4-16（时区类断言必须钉本地）。
- 归档于 2026-12-29 22:2x（§LOSS REGISTER 后补的 hf10 轮，即「lead-verify 当场入档」新纪律的第二次执行）。整目录 ~330KB，上限 1MB。
