# docs/v5-evidence/journey-release-2 · release 全动线复跑（终轮，2026-12-31）

> **canonical release 0.5.0-alpha1**（`E:\rust-target\release\gitrune-desktop.exe`，mtime
> **2026-12-31 07:16:26** / **71,759,872 B** / sha256
> `c74cb50f81b71dae59bb…11845111`，与 `rel.exe` 逐字节一致——rel.exe 为防镜像锁的临时副本，
> 已按纪律不入库，sha 在 `jr2-results.json["exe"]` 在案）。本轮 = **journey-rel2 前仆者中断后的
> 完成轮**：前仆 practice 轮 28/43（15 FAIL 全经分类为脚本侧），其修复清单（wake 步 /
> `status-clock-text` / every=0.006 打字 + 编辑器聚焦 / 断言移到 post-typing dump / stash
> 容忍 `??` / 新臂 push-fail 气球正文）全部落地后，**正式轮 `jr2-results.json` 77 断言
> 77 PASS / 0 FAIL**。无一处产品 FAIL。

## 动线（分段短进程，共享 GITRUNE_RECENTS_DIR=rec；每段 run() 前删 layout.* 防「wake=toggle」）

| 段 | 场景 | 关键断言（全绿） |
|----|------|------------------|
| J0 | exe 身份 | rel.exe==canonical（size/头 1MiB sha/mtime 三对）+ `--version` 逐字 |
| J1 | 欢迎页 → recent-0 → stripe-project wake | tree 8 行 + README/app.py；**hf15 时钟文本在 `status-clock-text`** == 本机 HH:MM（fix2）；branch chip + stripe 三钮 |
| J2 | Git 窗 → Log | 8 行 zero-input adopt（hf9）+ 8 车道 graph + 主题/refs 逐字 + **8 桶 == `git --date=format-local` 0 mismatch**（hf10/11）+ 桶族齐全 + `GITRUNE_TZ_OFFSET=0` 臂 6 项 UTC 帧 / 2 处时钟标签移位 |
| J2b | ⋮ 菜单 | hf5 序 Move<Resize<Maximize<Hide；**armed 行 dump fill 逐字 #d0dffe**（hf19/20；run1 误读 move 前 dump → 脚本修）；PNG #f7f8f9/#c9d8f6 车道 |
| J3 | blur 车道 | click→ACTIVE #d0dffe；焦点离场→INACTIVE **#e9eaee**（hf19 release 本尊）；log 行 focused→ACTIVE（hf16） |
| J4 | diff（Changes 双击 cart.rs） | divider 30/22 + lane 算术（582=(1194−30)/2）+ toolbar 40 + `1 difference` + **gutter 墨 #aeb3c2 ×5**（hf21）+ 双向标题 ↔；PNG 三靶逐字命中：**gutter #aeb3c2×204 / 整行 add 底 #edf8ed×88709 / 词药丸 #c5e9c5×1481**（hf13 F-B；见 §意外 2 的 fixture 教训） |
| J4d | 种子设置 → DARK | settings.toml `[appearance] theme="dark"` 直书生效（dark_system true）；**DARK 关键词墨 #cf8e6d ×4675**（hf23 PNG 道） |
| J5 | 编辑 app.py「ZZ」→ Ctrl+S | dump buffer（key `input`）+2B → 磁盘 +2B **sha 对账**（删除等式校验：dbl-click 落点在第 22 行）；脏标 dot/dotmark 键 + `•` 标签 → 保存后双双消失；git CLI 恢复干净交叉 |
| J5b/J5f | 编辑器/查找 | `#0033b3`×4675 + `#1750eb`×1989（hf23 亮板）；**Ctrl+F 键名 `f`+`Enter`（§4-18 非 Return）→ find-bar 12 键挂载 + query 'value' 入位 + `#fee6b1`×34471/`#fcd47e`×1031**（hf22） |
| J6/J6b | README 打字保存 / blur 替身 | 磁盘 == seed+`\n## rel2 note`（sha 账，见 §诚实 2）；caret/EOL/encoding/indent 四件；**失焦选区替身 #c9e3ff ×18973**（hf22 #13 PNG 道） |
| J7 | Ctrl+K 面板 | message 焦点 + 56 字主题**逐字全量入位**（post-typing dump，fix3/4）+ README auto-checked + **commit-button h=28**（hf18）+ tab band 28（hf14） |
| J8 | 提交 → 气球 adopt | **git CLI 对账**：HEAD 主题 == 打字逐字、`git show --name-only` == README.md；hf9 零输入 adopt（fps 960 + `--notice-fade-ms 90000`）；气球卡 radius **10** / fill #ffffffff / w340 / 栈底 **854**；**诚实申报：commit 气球 body=None，全文在 title（changes.rs:1026）——13px 正文道由 J11 承担** |
| J9/J9d | stash（容忍 untracked，fix5） | 对话挂载 + **scrim #00000029**（hf17b）；行 adopt（fps 960 墙钟道）+ CLI stash list==1 + porcelain 只剩 `?? loose/`；右键 Drop 卡 ok/cancel 同 scrim；drop 后 stash 空 |
| J10 | console（新进程） | bar + **empty 态**（日志进程内态 app.rs:844，NOTE） |
| J11 | **新臂：push-fail 气球正文** | `--evidence-action vcs.push` 无 remote 仓 → 气球先「Pushing…」后被 **Push failed 替换（同 key 一告警道）**；**body=git 原始 stderr**（`Internal:` 前缀申报，见 §意外 3）跨 CLI 对账 exit=128；**13px wrap 正文 h=140**（hf14 #12）+ 卡 radius 10/fill #ffffffff/w340/栈底 854；console 同帧 11 行（Cmd `git push` + fatal Err，hf11 本地钟 逐行==墙钟）；**全程零输入 adopt** |
| GX | 全局 | 19 段 stderr 无 panic；**19 own PIDs，用户窗 20748 未碰**（无 /IM）；终态 porcelain `?? loose/` + journey 提交居 HEAD + stash 空 |

## 意外（release 时序下才暴露的 lane）

1. **`--fps 240` 的虚拟时钟会饿死异步 adopt**：release 下 1 秒虚拟 ≈ 0.05 秒墙钟，commit/stash
   job 在「虚拟 t=20.5」其实只过了 0.3 秒墙钟——J8/J9 必须 `--fps 960`（前仆 jr2p 的 J8 空手而归
   即此机理，与 hf9 R13 同源）。J2 的 Log adopt 在 240 下无碍（job 早于首 dump 完成）。
2. **diff 词药丸 fixture 陷阱**：`CART_RS.replace("* 100 / 100  # guard", …)` 是**静默 no-op**
   （CART_RS 里没有 `  # guard` 子串），run1/run2 的「100→101」实际**删了个词**→ L 侧灰药丸、
   R 侧零 #c5e9c5，误判差点入产品账。像素取证（stripe 带 #aadeaa 存在、药丸带不存在）+ 源码
   `diff_text().truncate()`（app.rs:12900+）双重定位：改动 token 必须落在 **行首 ~40 字符内**
   （582px 面板截断线）。最终用 `::<i32>`→`::<i64>`，×1481 逐字命中。产品无错。
3. **气球正文带 `Internal:` 前缀**：engine 把 git stderr 包成 `Internal: fatal: …` 再入 body
   （notify.rs 测试只钉 body 透传，未钉前缀）。按 FAIL 纪律**如实记录**，不动断言的包含式判据。
4. **typing 车道三要件**（前仆 fix3 的展开）：编辑器窗口聚焦 ≠ 编辑器**面板**聚焦——dbl-click
   行开文件后仍需 `tap code-editor`；`type` 默认 every=0.02 在 release 掉字，every=0.006 全量；
   且 rune dump 把**每个字段 buffer 都发在 key `input`**（编辑器正文共享该键）——断言必须按键
   集合取等值，不能拿「最长 input」。
5. **welcome 树行本就不需 wake**：`--open` 后树即挂载（probe pA）；前仆 practice 里 tree-row-3
   找不到的真凶是**共享 rec 里残留的 layout.*.json 把 project 窗置为隐藏**（wake 变 toggle）。
   `run()` 前删 layout 后，J1 的 stripe-project wake 步照常绿（toggle-off 场景消除）。

## 诚实申报（harness 口径，非产品问题）

1. practice 轮 15 FAIL 全部**先分类后处置**，无一条断言被调走：12 条为脚本靶错（dump 时刻/键名/
   索引），3 条为 fixture/参数（药丸种子 no-op、fps 墙钟、layout 残留）——逐条注记在对应断言
   标题内（"run1 read …"字样），台账 = `logs/jr2-run*.log` 三轮。
2. J6 标签手误写 `+13 B`，实为 `+14 B`：`"\n## rel2 note\n"` 本身 14 字节，断言体
   `disk6 == README_V0 + b"\n## rel2 note\n"`（sha 两端逐字节）**通过**，delta 只是我数错了串长。
   字节账以 results 为准，标签差一在此申报（未改测重跑，重跑无信息增量）。
3. J8 的 balloon body lane 判据为 INFORMATIONAL（body=None 系产品设计，changes.rs:1026 +
   app.rs:15863 测试钉死）；真正的 13px wrapped body lane 在 J11 错误气球上证。
4. J2b PNG 中 #d0dffe 的 exact=0/near=25813：dump fill 是规格字节逐字，**像素**经 kit 的
   sRGB 半透明合成落在近邻簇——两值都记，判据走 dump 逐字 + PNG near 双车道。

## git CLI 交叉账（内嵌 jr2-results.json["gitcli"]）

- 8 桶逐字 == `git log --date=format-local` 帧；tz=0 臂 == UTC 帧（2 标签移位）。
- J8：`log -1 %s` == 打字主题（56 字全量）、`show --name-only` == README.md、HEAD^ == 种子
  head 789d394…。
- J9：stash list == 1 → drop 后空；porcelain 在 stash 后只剩 `?? loose/`。
- J11：`git push` 退出码 **128**，stderr 头与气球 body、console Err 行三方逐字对账。
- 终态：porcelain `?? loose/`，`log --oneline -3` 顶行 = journey 提交，branch main/feature +
  tag v1.0 + stash 空。

## 文件

- `jr2-results.json` — 77 断言机器账（checks/runs/gitcli/bytes/notes/pids/exe 全量 sha）。
- `jr2-run.log` / `jr2-run2.log` / `jr2-run3.log` — 三轮全输出（run1 5F、run2 2F、run3 **77/77**；
  每轮 FAIL 的根因注记在标题与上文 §意外）。
- `jf_run.py`（正式驱）· `j_lib.py`（库：seed/run/view/digest 车道，含 reset_layout 修正）·
  `jf_probe*.py` 三支探针（树/typing/find/push/dark/commit lane 的先导取证）· `j_archive.py`（归档器）。
- `jr2.j1.tree.0.json` `jr2.j1.tree.json` `jr2.j8.tree.2.json` — 三棵代表树整档（<300KB）；
  其余 61 棵转 `trees/*.digest.json`（status-keyed 首现规则，raw sha256+bytes 在
  `trees/_digest-manifest.json`）。
- `pngs-claim/` — 六张判据 PNG（j2b/j4/j4d/j5b/j5f/j6b，2880×1800）+ `_png-manifest.json` sha 账；
  前仆 practice PNG 已按其判据被正式轮取代，sha 账保留在 `logs/practice1.log` 一侧。
- `err/` — 19 段 stderr（全部只有 GPU 头两行）+ 各段 `*.script.json` 输入。
- `rec-evidence/` — 终态 notifications.json（气球 id5 Push failed **持久化在案**）/ commit-panel.json /
  settings.toml / recent.json。
- `logs/practice-jr2p-results.json` — 前仆 28/43 原账（15 FAIL 分类底稿，未抹账）。

## 纪律

Popen+taskkill 仅自记 19 PID（results.json["pids"]）；用户窗 **20748 全程未碰**、从未 `/IM`；
主仓 `E:\AIProjects\gitrune` **零 src 改动、零 git 写、零 commit**（演示仓 = %TEMP%\v5jr2\repo
脚本自建，含 8 提交 merge+tag+feature 分支，autocrlf=false）；release exe 未改名未杀进程。
本目录由 journey-rel2b 就地终态化（temp 不是证据的家——lead commit 时随批入库）。
