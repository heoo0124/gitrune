# docs/v5-evidence · V5 hotfix 证据归档（permanent archive of hotfix evidence）

> 为什么存在：2026-12-29 凌晨 Windows %TEMP% 清理一夜抹掉了 V5 大部分历史取证目录（见文末 LOSS REGISTER）。
> 教训：**temp 目录不是证据的家**。lead-verify 当场必须把 finals 复制进本目录并随代码一起 commit。

## 目录一览（哪个目录验哪个提交）

| 目录 | Hotfix | 验证的提交 | 最终 results.json | 断言 | 驱动脚本 | 最终证据日志 |
|------|--------|-----------|-------------------|------|----------|--------------|
| `hf2-splitters/` | hotfix-2 分隔条命中区补满长度轴 | `7c75bf5` | results.json（gap3 修复后 22/22；before-results.json = 修复前 exe 同脚本 12/22） | 22 PASS | gap3.py | gap3-run3.log |
| `hf3a-named-stripe/` | hotfix-3a 具名侧条接通 + 双击收起（D-76） | `8febbd3` | results.json | 55 PASS（run5, 0 FAIL） | hf3a.py | evidence-run5.log |
| `hf3b-branch-popup/` | hotfix-3b Branches 弹窗对齐参照（搜索行/Recent·Local·Remote·Tags/★收藏/⚙） | `4593f54` | results.json | 71 PASS（run7, 0 FAIL） | hf3b.py | evidence-run7.log |
| `hf4-layout-restore/` | hotfix-4 布局重启恢复（layout json 读回+消毒） | `44d316e` | results.json | 35 PASS（run2, 0 FAIL） | hf4.py | run2.log |
| `hf5-resize-menu/` | hotfix-5 ⋮ 菜单 Resize 子菜单（D-82）+ W12 chord 空枪真洞修复 | `f46e479` | results.json（run5） + reg3a/reg4-results.json（旧套件在新树回归） | 33 PASS + 回归 55/35 PASS | hf5.py（回归件 hf3a_reuse.py / hf4_reuse.py） | run5.log, reg3a-final.log, reg4-final.log |
| `hf6-dialogs/` | hotfix-6 对话框三笔偏差清账 D-24/D-72/D-73（Esc 关卡+只关最顶层 / Cancel 回 Update 卡字段保留 / 气球·工作树·多仓三张删除确认卡） | `3bc452b`+工作树（lead 待 commit） | results.json（60/60）+ results-before.json（旧 exe 7/7）+ reg5-results.json/reg4-results.json | 60 PASS + before 7 PASS + 回归 33+35 PASS | hf6.py、hf6-before.py | run-main-v4b.log, run-before.log, run-reg5.log, run-reg4.log |
| `hf7-changes-status/` | hotfix-7 Changes 行 chevron 对齐 + 明细 '/' 规范 + 状态栏 encoding/EOL/indent 鼠标弹层（状态栏无分支徽标=参照原样自check 定案） | `2f6fc49`+工作树（lead 待 commit） | results.json（54/54 = ab_checks 46 + c_checks 8）+ reg-gap3/hf3a/hf4/hf5/hf6-results.json 五份原账 + reg-summary.json/reg-summary2.json（六套回归轮账） | 54 PASS（六套回归合计 260 断言 0 FAIL） | hf7.py | run-ab3.log（主跑最终轮 TOTAL 46 checks, 0 FAIL + ALL DONE）, reg-summary*.json |
| `hf8-settings-live/` | hotfix-8 设置生效性审计（339 字段全量 pass + 21 键分类）+ 4 项 WIRE-NOW 接通（showToolWindowBadges apply 道、showToolWindowBars 门 stripe 条带、smallTreeIndents 20→12、vcs.limitHistory+historyLimit paths 封顶） | `d3009ca`+工作树（lead 待 commit） | results.json（run2 27 断言 = 26 PASS + 1 PART + 0 FAIL）+ reg3a-results.json（hf3a 回归 55/55 同 exe）+ classify.json（键级分类账，含 LIVE-ALREADY 逐项读取行） | 27 断言（1 PART=B3 boot 快照诚实申报）+ 回归 55 PASS | hf8.py（回归件 = hf3a.py 的 copy+patch：OUT 改道 + E4c 按 hf4 读回口径 74） | hf8-run1.log（21/1P/5F，五 FAIL=lead 裁定的 harness 靶错）, hf8-run2.log（最终轮 `MAIN TOTAL 27 checks, 0 FAIL, 1 PART`）, reg3a-run.log, test-full-hf8b.log（502 passed） |
| `hf9-release-wake/` | hotfix-9 **release 构建下异步任务不醒屏**（Log 永远 Loading…）：任务在飞时 arm keyed 自醒（50ms→1s→5s 退避梯）+ drain 即 cancel（静置回零帧），仅 apps/desktop/src/{app,main}.rs，crates/ 零改动 | `d020d54`+工作树（lead 待 commit） | results.json（**18 断言 0 FAIL** = 13 harness + 5 live-window）+ results-harness.json + wake-*/cpu-* 原始 json | 13 PASS harness（R13=严格 60fps 新旧双 0 的**墙钟饥饿申报行**，非产品差）+ 真窗 A/B W1-W4/C1（旧静置 60.18s→新 0.93s；旧 12s 输入→adopt@12.03s；静置 CPU 0.0%）；单测 +7 → 509/509 | h9suite.py（harness 套件，H9RUN 每轮 fresh rec）+ h9wake.py（真窗零输入/指针事件 A/B）+ h9cpu.py（静置 CPU）+ h9time/h9probe/h9real（虚拟时钟机理取证）+ h9results.py（组账） | h9-suite-final.log（`SUMMARY 13/13 pass`）, cargo-test-final.txt（509/0）, cargo-check-final.txt（0e/0w Finished）, vfy-old.tree.json（旧 exe 同帧：0 log-row + log-loading）/vfy-new.tree.json（新 exe 同帧：2 行+详情）+ old-time.tree.8.json（旧 exe --at 120 饥饿-自愈旁证@虚拟61）, h9-old-stall.png / h9-new-loaded.png |
| `journey-release/` | **release 构建全程用户动线复跑**（新纪律 v5-lessons §4-15：异步/UX 回归上 release）：开仓→log→diff→改文件→Ctrl+S→提交×2→回看 + 附录（stash 空态/⋮ 序/气球落档/console/welcome），exe = E:\rust-target\release 19:02:44（hf2–hf9） | `5d1b189` 构建产物（无 src 改动、无 git 写） | results.json（**61/61 PASS**，practice 62 含一行重复账，final 61） | 61 PASS（J2=hf9 唤醒道 release 端到端首证；J4=打字→磁盘字节+脏标两态；J5a/b=提交链 git CLI 对账 + 气球 adopt 于无输入窗内；J6=跨进程回看 'Moments ago'） | journey_rel.py（分段短进程共享 rec-journey；--tree-at 逗号单旗、fps 960 提交段、first-occurrence 键表——三处 harness 口径注记在脚本头/§log） | run.log（`SUMMARY final: 61/61`）+ stage-trees.json（各段裁剪键表 52KB）+ j2-log-loaded/j3-diff/j5c-commit-panel/j6-review 四 png |
| `hf10-timezone/` | hotfix-10 **日期桶与时分改走系统本地时区**（本机 UTC+8，19:44 本地提交的 Log 日期列渲染 **Today 11:44**，整整少 8 小时：①log.rs `format_timestamp` 的 day() 与 `clock_of` 全程走 epoch（UTC 日界 + UTC 时分）②W8 状态栏时钟 app.rs `clock_hhmm` 另一路**硬编码 +8\*3600**（V4 S6-1 约定）——两处各错一半，合起来把「本地」做成了巧合）：`local_offset_secs()` OnceLock 一次解析（`GITRUNE_TZ_OFFSET` harness hook → `rune::LocalTime::at(now).offset` → OS 无解落 0/UTC 并 NOTE，**零硬编码区兜底、零新依赖零 unsafe**）+ `format_timestamp_at/clock_at/date_range_label_at(ms, now, offset)` 偏移注入式纯函数（w7 既往断言经 offset=0 钉回），仅 apps/desktop/src/{log,app}.rs +175/−28，DST 快照语义已申报 | `5a8a2ce` | results.json（**17/17 PASS** A/B 双镜像同仓）+ results-hook.json（**5/5** TZ hook 覆盖矩阵）+ gap3-rerun-results.json（**22/22** 旧套件回归）+ ab-trees-digest.json/hook-arms-digest.json（dump 逐字键表）；**before.exe/rel.exe 两枚 ~71.7MB 镜像未入档**（可重编产物，mtime+sha256 在 results.json 与本目录 README 在案） | 17 PASS（锚点行 `Today 12:21`→`Today 20:21` 逐字对拍 python now(tz=+08)−100min 的**本机墙钟**，不再拿 UTC 钉死 fixture 自证；row-0 差分道两臂不变；状态钟两臂皆本地 22:01/22:02）+ hook 5/5（同一枚修复后 exe 只换偏移**值**即复现修复前行为：`0`→Today 12:2x、`-18000`→07:2x、`50400`→02:2x，跨日界两个方向；debug 镜像默认道 20:2x）+ 回归 gap3 22/22 + `cargo test --lib` **512/0**（+3 条 `h10_*`）+ `cargo check --all-targets` 0e/0w + lead 真仓独立复验 **8/8 桶**逐字吻合 `git log --date=format-local` | h10.py（A/B 主驱，`H10_OUT` 改道，唯一变量=二进制）+ h10b.py（hook 矩阵 + debug 臂）+ gap3 套件复跑 + lead-verify/tzab.py（架构师真实仓活窗复验） | h10-run-final.log（`SUMMARY: 17/17` 与两臂日期列逐字）, h10b-run.log/h10b-run-final.log（`SUMMARY hook: 5/5`）, gap3-rerun.log/gap3-rerun-final.log（`TOTAL 22 checks, 0 FAIL`）, cargo-test-lib-final.txt（512/0）, cargo-check-final.txt, clippy2.txt（12.5KB 全文；其 2 处红经逐字核实均为 `5a8a2ce~1` 既有行 app.rs:10929 / diff.rs:464，与 hf9 gates 同口径，本档不等于已修）, build-release{,2}.txt（canonical 被用户窗锁死的 os error 5 原始留档）, docadd.txt（worker 交件账 + 同类残留派单）, gap3-a1/gap3-a2.png；**未入档**：六枚 374KB 原始 tree、架构师 3.4MB 真仓树（均可重编，已转 stage-trees 式 digest） |



每目录内容：`results.json`（最终轮机器账，`{exe_mtime, checks[], pids[]}`，全部 `ok:true`）、最终一轮完整证据日志（`[rc=0] <tag>` + `PASS <断言>` + 末尾 `TOTAL n checks, 0 FAIL`）、`HANDOFF*.md`（worker 交件账，含引用行号）、主驱动 `.py`、≤3 张代表性截图（`e*`/`a*` 前缀 = 场景号，与 results.json 断言前缀一致）、`lead-verify/`（架构师独立复验的最小件：探针 .py + 关键 script/tree json 或 png）。

截图速查：`hf3a/e2.png` 具名宽条+标签；`hf3a/e3.png` ⋮ 右键 Show Tool Window Names 菜单；`hf3a/e4b.png` 拖拽提交后 74px；`hf3a/lead-verify/named.png` lead 亲验窗；`hf3b/e1.png` 弹窗四组全开；`hf3b/e2.png` 搜索过滤（Recent 组消失）；`hf3b/e6.png` ⚙ 选项三行；`hf4/e1a.png` A 程拖 360；`hf4/e1b.png` B 程 fresh 进程仍 360；`hf4/e3c.png` 跨进程双击还原；`hf5/e1b.png` ⋮ 行序 Move To/Resize/Maximize/Hide；`hf5/e1c.png` Resize 四行展开；`hf5/e3a.png` ×10 Resize Down 钳在 90；`hf2/a1.png` 竖把手全长；`hf2/b1.png` 中点拖拽生效；`hf2/c1.png` 底部把手。`hf6/c3-card.png` 气球删除确认卡逐字；`hf6/b2-confirm.png` Reset 确认叠在 Update 卡上；`hf6/d3-held.png` 工作树占用删除卡。`hf7/a0-git.png` Local 页 chevron 对齐后的行形态（9 个 tree-chevron-pad 真 rect、裸名 + '/' 明细，run-ab3 最终轮）；`hf7/b3-crlf.png` 点 status-eol 弹出的 LF/CRLF/CR 菜单（真 rect）。`hf8/i-on.png` smallTreeIndents ON：.gitrune 展开后 d1=98/d2=110（OFF 对位 106/126）；`hf8/h10.png` paths=src + historyLimit 10 的 Log 封顶页（10 行 + Paths chip）。`hf9/h9-old-stall.png` release 旧 exe Log tab 死挂（**成对 vfy-old.tree.json：0 log-row + log-loading 为判据**，缩略图观读有歧义，见 v5-log hf9 过程账⑤）；`hf9/h9-new-loaded.png` 修复版同场景 2 行 + 详情（vfy-new.tree.json 151 键级铁证另见 R2）。

## 复现（reproduction pointers）

驱动均为 ASCII python3（3.8 跑通），依赖 debug exe 的取证 CLI：`--open <repo> --size 1440x900 --script s.json --tree t.json --at <sec> [--evidence-action <id>]`，每场景用 `GITRUNE_RECENTS_DIR` 隔离，Popen 后只 taskkill 自己记录的 PID。

1. 先 `cargo build -p gitrune-desktop`（CARGO_TARGET_DIR=E:\rust-target）得到 debug exe；
2. 驱动默认 `EXE=E:\rust-target\debug\gitrune-desktop.exe`，可用环境变量覆盖：`GAP3_EXE / HF3A_EXE / HF4_EXE / HF5_EXE`（hf3b.py 与 lead-verify 探针是硬路径，需要时手改）；输出目录写死 `%TEMP%\v5h3a` 等，源文件头注即口径；
3. demo 仓由脚本自建：gap3/hf3a 建 `%TEMP%\v5demo\shop`，hf3b 复制成 `shop-h3b` 并配 origin/tags/favorites 种子，hf4/hf5 用 `shop-h4`/`shop-h5` 副本——**跑前若 %TEMP% 又被清，脚本会重新造，无需手工准备**；
4. 复现历史轮请 checkout 对应 commit 重编 exe（表内提交号）；results.json 的 `exe_mtime` 就是当轮 exe 时间戳，对得上才算同一轮。

机器账之外的口径（测试数 450→456→474→481→484、cargo/clippy 尾巴）在 `docs/v5-log.md` 各 Hotfix 节与 HANDOFF 里有原样记录，当轮完整 test log 未入档（属构建产物级，v5-log 已引用）。

## LOSS REGISTER · 2026-12-29 %TEMP% 大清洗

当夜清理摧毁了 hotfix 之前的绝大部分原始证据，永久丢失（数字账仍被 `docs/v5-acceptance.md` 引用，但那些 %TEMP% 路径已是**历史引用/dead paths**，不可回访）：

- `v5final\`：终验全家桶——journey R4 65/65（results.json+evidence-run.log）、21 屏 wall（wall\N-screen.png + wall-map.md + manifest.json）、recount.cjs、tools\extract-coverage.cjs。acceptance §头部/§4/§5 的来源列全部指向这里。
- `v5w4\`–`v5w13\`（含 `v5w1`、`v5w3`）：W4–W13 各切片的 coverage.md 逐项原表、results.json、tree/png 原始 dump（acceptance 表格 G5–G21 的「来源」列）。`v5w2` 早在 12-27 已登记 LEDGER-LOST（acceptance:27,52），本轮再无可恢复。
- `v5crash\lead`（架构师 12-28 中检探针目录；`v5crash` 只剩 `gap3\`，其内 `gitrune-before.exe` 141MB 未入档，属可重编产物）。
- 幸存（已入本档）：`v5h3a\`、`v5h3b\`、`v5h4\`、`v5h5\`、`v5h6\`、`v5h7\`（含 regr\ 六套回归输出）、`v5crash\gap3\`，以及配套 lead 复验目录 `v5h7lead\`（l1–l4.py + E*/d1 tree dumps）、 `v5h3alead(2) / v5h3blead / v5h4lead / v5h5lead / v5h5rel`（最小件已进各 `lead-verify/`，其余为可再生物）；`v5demo\shop*` 演示仓由脚本自重建。

**新纪律**：今后每个切片/热修，lead-verify 当场把 finals（results.json + 最终 run log + 驱动 .py + 2–3 张 png + handoff 副本）复制进 `docs/v5-evidence/<slice>/`，与代码同一批 commit；`docs/v5-acceptance.md` 中残留的 %TEMP% 路径不再回填修复，读时一律按历史引用处理。

## 入库注意

- 仓库 `.gitignore` 有全局 `*.log`，本目录靠追加的 `!docs/v5-evidence/` + `!docs/v5-evidence/**` 例外存活（png/json 本不受限，log 靠此两行）。
- 证据 run log 是 PowerShell 时代产物，编码为 UTF-16LE/BOM 混合，属原始字节保真，**不要转码**；用 `Get-Content` 或 `open(..., encoding='utf-16')`/`utf-8-sig` 读。
- 同上口径适用于 `hf7-changes-status/`：`results.json`、`reg-*-results.json`、`reg-summary*.json`、`run-ab3.log` 与 `lead-verify/l4.py` 均为当轮原始字节（CRLF / UTF-16LE+BOM / UTF-8+BOM 混合，**不要转码**）；本 README 与新增文档本身仍 LF/no-BOM。
- 本目录禁止放 exe/node_modules 等可重编产物；单目录体量控制在 ~1.5MB 内。

