# GitRune V5 · 前人经验总结（V3 + V4 + Windows 迁移实测）

> 本文件是 V5 的**唯一经验入口**：合并 V3 失败复盘、V4 复盘与交付日志里的教训，加本轮（2026-12-24）Windows 实测新学。
> V5 基线 = `main`（Tauri 参照产品 + `crates/ide-*` git 引擎）；Rune 桌面壳**重搭**，rune 用最新 dev；`rune-v4` 只作**只读参照**，不整体继承。
> 旧文档定位：`docs/v4-gap.md` / `docs/v4-retrospective.md` / `docs/v4-log.md` / `docs/v5-start-prompt.md` 是 V4 过程记录，**按画面/口径参考，不作现行注入面**；`docs/archive/v3/` 只读历史。

## 0. 三版判定史（各一句，别重复犯）
- **V3 失败**：40/40 任务全 ✅、105 单测 + 24 脚本全绿，用户打开两个 app 一眼判定薄壳（Log 是 50 条平表、编辑器单个 textarea、无状态栏）。根因 = **验收全为自证**。
- **V4 进步但未达标**：清单口径下全绿（190/190 lib、13/13 回归、菜单静态 179=60.5%），但用户截图对照仍查出 **14 项可见差距，其中 9 项从未进过清单**。根因 = **清单单位是"控件 key"，不是"同屏信息"**。
- **V5 起点**：画面级清单先行；参照产品在**本机**实测；Windows 是主战场。

## 1. 验收口径（血换来，不许再退）
1. 唯一标准 = 对照参考产品**同屏字段集 diff 为空** + 新旧并排截图。
2. 清单单位 = "画面 / 用户任务"，不是控件 key，不是功能名。
3. "存在" ≠ "信息密度对齐"：少一列日期也算没达标。
4. 视觉层必须在验收体系内（AX 树看不见配色/密度/图标，而用户第一眼全是这些）。
5. "上游/kit 边界"结论**必须先答三问**再登记：清单里有没有？能不能做？为什么不做？——不许拿边界掩盖漏项。
6. 机检路径 ≠ 用户路径：每里程碑先走一遍"用户 10 分钟动线"（开仓→浏览 log→看 diff→改文件→提交→回看），逐屏存档，再进机检。
7. 无新 app **真窗口证据**的"绿"不算过；**用户截图是唯一终审**。
8. 不许用自写脚本断言代替对照验收；断言尽量从参照产品 AX/tree 自动生成。

## 2. 参考产品到底是什么（本机实测，别再照抄旧文档假设）
- 旧文档写的 `/Applications/GitRune.app`（Tauri **0.1.39**）是**另一台 macOS 机器**上的东西，本机不存在。
- 本机参照 = `C:\Program Files\GitRune\gitrune.exe`，**确证是 Tauri 产品**（二进制内含 `tauri` / `wry` / `webview2` / `dev.gitrune.app` 字串）；exe 资源里 `ProductVersion=0.1.0` **不可信**，真实 bundle 版本从内嵌字串读到 **0.1.36**。
- 数据目录：`%APPDATA%\dev.gitrune.app\`（recent.json / settings.toml / history / window-groups.json）+ `%LOCALAPPDATA%\dev.gitrune.app\`（EBWebView 等）。**参照产品在装机当天确实被用来打开过本仓库**（recent.json 里是 `E:/AIProjects/gitrune`），所以 Windows 侧"新旧并排"可成立。
- **待拍板（§8-1）**：清单基准用"已装的 0.1.36"，还是从本仓库 `main` 现编一个（`pnpm tauri build`）以保证版本口径与基线严格一致。0.1.36↔0.1.39 的差会污染整条清单。
- 铁律不变：**参照 app 不删、不换、不污染**。

## 3. 协作纪律（V4 后半段已收敛，直接沿用）
- 架构师不写业务代码，一律派 code-worker；任务单必须贴全**已核实 API** + 逐条验收清单 + 允许"近似"的口径。
- 每 1–2 个函数**增量落盘**；监工查询必答；30 分钟节拍；只读停摆 → 催办 → 撤换（V4 有 6 次只读停摆，其中 s7 首 worker 零写入被撤，重派加"第 2 轮起每轮含写入"后 45 分钟交付）。
- **同文件组只允许一个 live worker**（V4 两名 worker 并发同文件互踩过）。
- **不信 worker 汇总**：架构师以测试/命令原样输出复验（V4 有一次自报 180 项、实写 2 项且测试 FAILED 未同步）。
- 提交一律 `git commit --no-verify` + **逐文件 `git add`** + `git show --stat` 核对：仓库 lint-staged 钩子会卷入无关文件（V4 首提交曾卷入 +1055/−487，只能 reset 后重建）。
- 文档归档用原样搬移 / `trash`，**禁 `rm`**。
- worker 交付前必须自报"与参考产品差哪几项"。

## 4. Windows 迁移实测坑（本轮新学；macOS 文档里一条都没有）
1. **主线程栈只有 1MB**（macOS 是 8MB）。rune 的渲染/present 递归更深 → 直接 `STATUS_STACK_OVERFLOW (0xC00000FD)`，表现为 `--snap` 与**真窗口同崩**（pwsh rc = -1073741571）。
   修法（已落地并亲验）：`apps/desktop/build.rs` 对 MSVC 目标发 `cargo:rustc-link-arg=/STACK:16777216`。核验 = PE 头 `SizeOfStackReserve=16777216`，且**不经 editbin** 的原生 exe `--snap` rc=0、出 2400×1600 真图。今后新 bin 由这条 build.rs 统一覆盖，**别再手工 editbin**。
2. **`std::fs::canonicalize` 返回 `\\?\` 扩展前缀**（macOS 没有）。实测后果：
   - `strip_prefix(root)` 失配 → 相对路径退化成裸文件名（`big.rs` 而非 `src/big.rs`）、面包屑少一级、tab key 找不到；
   - 更严重是**真实运行期 bug**：remote 路径被写成 `\\?\C:\...` → `Push failed: Internal: ssh: Could not resolve hostname \\?\\c:`。
   规矩：Windows 上比较/裁剪路径前先剥 `\\?\`（`dunce` 或手写 strip），或干脆只做词法清理不 canonicalize。
3. **分隔符**：`to_string_lossy()` 给 `\`。展示与断言口径要显式 `replace(\x27\\\x27, "/")`（V4 已在 engine.rs `rel_path`、app.rs 相对路径两处做了，漏的地方就红）。
4. **CRLF**：本机 `git --system core.autocrlf = true`（Git for Windows 装完默认）。测试写 LF fixture 再经 git checkout 回来变 CRLF，`assert_eq!(disk, "main\n")` 必红（V4 有 9 处）。规矩：**测试内建仓一律显式 `-c core.autocrlf=false`**（或 `.gitattributes` + `core.eol=lf`），绝不依赖机器配置。
5. **shell 与路径**：WSL 的 `/bin/bash` 在这台机器是坏的（`execvpe /bin/bash failed 2`）——要 shell 就用 Git 自带 `bash.exe`（MSYS 5.1）。`mktemp -d /tmp/...`、`sips`、`screencapture`、`swift`、`osascript`、`open -a`、`.app` 全是 macOS-only ⇒ **V4 的 31 个 `apps/desktop/scripts/t*.sh` 与 `build-macos-app.sh` 在本机全部不可用**，V5 需要跨平台取证脚本（建议 Python 统一驱动，别写第二套 bash）。
6. **取证目录**：Windows 无 `/tmp`。统一落 **`%TEMP%\v5gap\`**；旧文档里的 `/tmp/v4gap`、`/tmp/v5gap` 在本机不存在，也不会随 git 同步。
7. **解析 tree dump 用 Python，不要用 PowerShell `ConvertFrom-Json`**：rune 的 tree.json 含 `›`(U+203A) 等字符，PS 解析会抛 ArgumentException。注意本机 `python3` 解析到 WindowsApps 的 3.8 存根、真实解释器 `D:\app-tools\Python\python.exe` 是 **3.8**：不支持 `list[str]` 等新语法。
8. **网络/代理**：`HTTP(S)_PROXY=127.0.0.1:7890`。cargo 走 GitHub 偶发 `schannel: failed to receive handshake`（自动重试 3 次，`cargo fetch --locked` 最终 exit 0）。`apps/desktop/.cargo/config.toml` 里 **`git-fetch-with-cli = true` 必须保留**（内建 libgit2 fetch 会被这台机器代理卡死）。
9. **离线喂 rune 锁**：本地 `E:\AIProjects\rune` 就有目标 rev 时，绕网：
   `git --git-dir=%USERPROFILE%\.cargo\git\db\rune-<hash> fetch E:/AIProjects/rune <rev>:refs/commit/<rev>`。
10. **工具链**：默认 `stable-x86_64-pc-windows-msvc`（另装 1.99.1 msvc 与 stable gnu）。`~/.cargo/config.toml` 给 windows-gnu 钉了 self-contained 链接器，因为系统 PATH 里 `D:\app-tools\mingw64` 是 2018 年 MinGW 8.1，会产出运行期 `0xC0000139` 的 exe ⇒ **V5 一律用 msvc，别切 gnu target**。VS 2022 BuildTools 已装。
11. **rune 的 Windows GPU 后端**：`metal-backend` / `metal-wgsl-compiler` 在 Windows 是 no-op；实际走 wgpu/DX12（本机日志 `rune: GPU "Intel(R) UHD Graphics 630" (wgpu; Dx12, IntegratedGpu)`），`cpu-boot` 提供软栅格回退与无 GPU 兜底。`direct-dx12` 是 opt-in、V4 没开，**别顺手开**。rune 自带集成测试的 `--snap` 一律配 `--scale 1`，可照抄该口径。
12. **Windows 版 cua（桌面自动化）= 只能观察**（2026-12-24 19:25 实测推翻上一条"可作补充截图"的说法）：运行时无 `launchApp`/`screenshot`/`listWindows`（`getCapabilities().methods` 是跨平台清单，不可信）；`getApp().getWindows()` 返回的窗口对象只有元数据（`windowId/appName/title/bounds/isOnScreen/onCurrentSpace`）；app 级无障碍报 `Application-level accessibility is not supported on current platform; observe a window instead`。⇒ **新 app 侧证据一律用 rune 自带 `--snap` + `--tree`**（栈修复后 rc=0、出 2400×1600 真图，且确定性、不被遮挡/锁屏影响）；**参照（Tauri）侧证据 = `main` 源码（`src/` 字段集、`locales/text/{en,zh}.json` 文案、`platform/keymaps/` 键位、`styles/tokens.css` 配色）+ 用户提供的实机截图**；不要指望用 cua 截参照窗口。
13. **数据隔离**：Rune 壳自己的目录是 `%APPDATA%\dev.gitrune.rune\`，**绝不共用参照的 `dev.gitrune.app`**（V3 因共用被用户判为缺陷）。所有运行/测试一律带 `GITRUNE_RECENTS_DIR=<临时目录>`，事后核对参照 `recent.json` 的 mtime 未变。
14. **git**：本机 `2.38.1.windows.1`；`git rev-parse --short` 一次只能接一个 rev。
15. **异步 UI 回归一律在 release 构建上再跑一遍（hotfix-9 血换，2026-12-29）**：debug 帧成本 ~10× release，会把「后台任务完成 vs 帧/醒屏」的时序缺陷整段掩盖——release 真窗下 Log 页 adopt 拖到 ≤60s 分钟 tick 或下次鼠标输入（即「永远 Loading」），debug 下同一树表现正常。且 rune headless `--script/--at` 走**虚拟时钟**（每循环步进 1/fps）：release 快速帧下 30 虚拟秒只给后台线程 ~0.5s 墙钟——「debug 有行 / release 无行」的机检对照本身可能是墙钟饥饿伪证；时序类断言须配 `--fps 240` / `--realtime`，或直接真窗零输入 + 文件标记（取证套件见 docs/v5-evidence/hf9-release-wake）。
16. **时区类断言必须钉本地**——日期桶/时分的行为证据要用**本机墙钟对拍**（python now(tz=本地)），不能拿 UTC 钉死的 fixture 自证；纯函数把 offset 做成参数（偏移注入），live 路径只解析一次系统时区（rune::LocalTime），并申报快照-DST 语义（hotfix-10：UTC 桶 + 硬编码 +8 两处各错一半，journey 真仓 19:44→Today 11:44 才暴露）。
17. **时间/日期渲染统一走 `log::local_offset_secs()` 单源**——散点 `+8*3600` 与「UTC 日界算绝对日期」都是同病：本机恰为 +8 时全绿、换区即错；纯函数一律 `_at(ms, offset)` 注入接缝、旧钉值转显式偏移用例（**不许删**），日历日共用 `local_day_at`，elapsed-duration 道保持无帧算术不动（hotfix-11 清账 menu/notify/stash 三处硬编码 + github/model 两处 UTC 日尾道 + logview 详情钟）。
18. **脚本 `--script` 的按键名走 script-name 表（`"Enter"`），不是 chord 别名表**：脚本步 `key.name: "Return"` 在 kit 查不到 → `unknown key Return` 整体中止、rc=2 秒退（hf22 实测：tooling/script.rs:379 `named_key_from_str` 只认 dom/script 名；key_table.rs:104 的 `["enter","return"]` 别名归 chord 解析器）。写驱动脚本用 Enter/PageDown 等 DOM 名。
19. **主题/调色板派生的测试断言必须 (a) 持 `THEME_LOCK` 且 (b) 走按模式钉定的读路（`tokens_for` 类）——只有锁挡不住无锁产品写者把值灌进 `OnceLock`（hf23 TOCTOU：`tokens()` slot 选模式后闭包逐条 `lookup()` 再读全局，toggle_theme app.rs:4675 / gear-theme app.rs:8550 在初始化窗口翻板，dark 值永久缓存进 light 槽；修复=按钉住 mode 构束 build_tokens(dark)）。
20. **事故恢复：索引级破坏 ≠ 内容丢失**：并行 worker 误留 **1652 个 staged 删除**（`git rm --cached` 类误用）而 HEAD==origin 时，`git reset --mixed HEAD` 一步恢复、零丢失（工作树内容从未被动过）；事后逐文件 sha 对 HEAD 校验，1591 个证据文件全量吻合。教训：**任何 git 索引级操作前后必须 `git status --porcelain` 计数留档**（先例 `%TEMP%\v5ci\porcelain-before/after.txt`）。
21. **死工断言不可照抄**：前工称 cookie「无修补版本」、拟走 `deny.toml` ignore，实查 advisory DB `patched >=0.18.3` ⇒ 直接升级解决。接盘时对遗留结论必须独立复核：cargo-deny 基线 9 错精确复现 → 升级后 4 项全绿（见 e0fc5d0 / 897536d / 911a21f 三提交与 CI run 52924742597 success）。

## 5. `main` vs `rune-v4` 到底差什么（决定 V5 能复用啥）
- 差异面实测：`git diff --stat main rune-v4` = **70 files, +29490/−81**，其中 **`crates/` 与 `src-tauri/` 零差异**，其余全在 `apps/desktop`（48 文件，V4 的 Rune 壳）+ docs。⇒ **从 main 起不丢 git 引擎**，丢的只是 V4 那套壳代码。
- 引擎地基在 Windows 已实测干净：`cargo test -p ide-core --lib` **79/79**、`cargo test -p ide-vcs --lib` **48/48** 全绿。
- V4 壳在本机的已知红：`cargo test --lib` **140 passed / 50 failed**，根因高度集中在 §4.2（`\\?\` 前缀）、§4.3（分隔符）、§4.4（CRLF）三类 ⇒ 属可修移植项，不是逻辑坏。
- 从 `rune-v4` 可复用的是**知识不是代码**：`docs/v4-gap.md` 终账与逐区域出口标准、31 条 `t*.sh` 的**断言意图**（哪些键/哪些交互必须存在）、app.rs 里已核实过的 rune API 用法与"哪些是 kit 边界"的取证结论（如编辑器行级 AX 是 kit 边界：对外仅单个 AXTextArea，子树零逐行节点）。

## 6. rune 版本策略（V5 明确覆盖 V4 铁律）
- V4 铁律是"锁 `0519b5b2`、不追新版"。**V5 按用户指令改用最新 rune**（本机 `E:\AIProjects\rune`，`dev` = `fe9b5cfd`，2026-12-24）。
- 代价与规矩：rune 的 `dev` 是快进式活跃分支、API 会变 ⇒ **每次开工固定一个 rev、写进 Cargo.lock 并在本文件追加一行记录**，不许边开发边漂；跟版前先读 `E:\AIProjects\rune\CHANGELOG.md` 的 `## dev` 与 `changelog/unreleased/`。
- 收益方向：`rune-kit-core::CodeEditor`（不自写编辑器）、DiffView/分栏、Tree/Menu/Popover、`--tree`/`--script`/`--snap` headless 取证、`accessibility` 树、`--cpu-boot` 软栅格回退、`virtual_rows`/`memo` 等性能纪律（rune 的 AGENTS.md 明令：帧循环内禁文件 IO；Windows 上每次 open/`MoveFileExW` 还会走杀软过滤回调并可能 sharing violation——写盘动作要放后台线程）。
- 仍然禁止：改 `crates/ide-*`；把 CodeMirror JS 搬进来。

## 7. V5 开工顺序（第一步仍然只做清单，不写业务代码）
1. 读本文件（经验面）+ main 的 `AGENTS.md`（参照侧架构）；`docs/v4-*` 与 `docs/archive/v3/` 只作参考。
2. 敲定参照 app（§8-1）。
3. 做**屏幕级清单 v2**（取证口径按 §4.12/§9：参照侧=源码字段集+文案+键位，配用户实机截图核对；新 app 侧=`--snap` PNG + `--tree` JSON）：逐屏枚举参照 app 的**可见字段集**（欢迎页 / 工作台 / 项目树 / 编辑器 / Local Changes / Log 选中与 diff / Stash / Console / Worktrees / 原生菜单 / 状态栏 / 通知，预计 20±5 屏），每屏三列「参照见 / 新 app 见 / 差」，证据落 `%TEMP%\v5gap\`。产出 `docs/v5-gap.md`。
4. 清单交用户确认后才切片实现；首批候选 = V4 已知 9 项漏项（Log 日期列 / 真折线图 / Paths 过滤 / diff 折叠「N unchanged lines」/「N differences」计数 / 顶栏三下拉 / 树图标体系 / 编辑器工具行 / refs 徽标位），但**必须按新清单口径重核，不当免测清单**。
5. 每里程碑走"用户 10 分钟动线"并逐屏存档；blocked 登记强制三问（§1-5）。

## 8. 待用户拍板（不拍就停在这几处，不猜）
1. **参照 app**：用已装的 0.1.36，还是从 `main` 现编一个版本严格一致的参照？（影响整条清单基准）
2. **V5 的新 app 只做 Rune 原生**、main 的 Tauri/React 侧（`src/` + `src-tauri/`）就此冻结为参照实现——对吗？
3. **Windows 交付形态**：只要裸 exe + 临时目录跑通取证，还是要 NSIS 安装包 / 开始菜单项？
4. **rune 跟版节奏**：固定一个 rev 后按需 bump（§6），还是每里程碑 bump 一次？

## 9. 用户最高指令（2026-12-24 18:46，覆盖一切默认）
- **V5 的 Rune 壳必须"最大还原" Tauri 版的壳与界面操作**：布局、面板结构、工具条按钮、原生菜单、快捷键、文案、配色全部以 Tauri 版为准。**规格来源不止截图/AX——`main` 分支上就有参照产品的完整前端源码**：`src/workbench/`（布局与贡献点）、`src/ui/`（设计原语）、`src/features/vcs/` + `src/features/github/`（Git/GitHub UI）、`src/styles/tokens.css`（配色与度量唯一权威）、`src/platform/locales/text/{en,zh}.json`（文案表，逐条对齐）、`src/platform/keymaps/`（默认键位）。写任何一屏 UI 前先读对应源码，把字段集/动作 id/快捷键原样搬进 rune 实现；差距清单的"参照见"列直接引源码 + 实机双证。
- 这条同时收紧 §1-7：以后所有"近似/占位"必须注明 Tauri 源码位置与差距，能被源码验证的不许靠记忆。
## 10. 远程访问与本机网络（2026-12-26 实测记录）

- 本机出网强依赖 127.0.0.1:7890 本地代理（系统 ProxyEnable=1；裸连 controlplane.tailscale.com / mcp-gw.dingtalk.com 均不通）。代理客户端没跑 → dws 事件订阅连挂 10 次自停 = IM 入站挂（00:53 事故，22:19 恢复实证）；群消息"没回"先查 7890。
- 代理开启会劫持 dws/tailscale 的系统代理流量：已在 注册表 ProxyOverride + 用户 NO_PROXY 加 tailnet bypass（100.64.0.0/10、fd7a:115c:a1e0::/48、*.ts.net；原值已记录）。
- Windows netcheck 两次（12-25 23:36 / 12-26 23:08）一致：UDP ✓、MappingVariesByDestIP=false（易 NAT）、PortMapping 空（UPnP 未得）、IPv6 无、最近 DERP lax/sfo ≈176ms。
- TailRemote 2.4.0（装于 C:\Program Files\TailRemote，2.5.0 可 `tailremote update`）：host Ready；Mac peer 中继从 syd(506ms) 漂到 hkg(464ms)（重连后改善）；direct connection not established（tailscale ping 六发全 relay）。P2P 待 Mac 侧：代理别用 TUN（劫持 WG UDP）/家里光猫 UDP 41641→Mac 转 Full Cone；短期方案 = Data Saver + hkg 或换 EasyTier(TCP 中继)/同内网 Direct 模式。peer-relay-servers=[]，1.106.6 无接入口。
- 16:04–16:16 曾发生 72 项 MSI 卸载（VS BuildTools+SDK 被清）导致 W6 全停，19:04 重装恢复（link.exe 回 C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\，SDK 10.0.22621）——来源未查明（疑清理软件/升级动作），再发生先查这个清单。
- 另：github push 需设备码授权（Fine-grained PAT 是最省事路线，用户暂缓）；GitHub.UI 挂起进程要一并清。
- 取证脚本清理纪律（12-28 补充，lead 自纠一次误杀）：`taskkill /IM gitrune-desktop.exe` 会连带杀掉**用户正在实操的同名窗口**（已发生一次，用户 release 窗口被取证轮收掉）。凡桌面有用户会话在用的 exe，harness 必须**只杀自己 Start-Process 返回的 PID**（`/PID <n>` / process.kill(pid)），禁止按映像名全局杀。另：用户实操反馈通道确认两条无害日志——`rune: GPU "..." (wgpu; Dx12)` 为引擎选卡启动告知；`Action "x" is not wired yet — W14/W15 ...` 为 toast-parity 政策在位的表现（settings.rs 分组行闪退已同日 hotfix 83a7fd3 修复并复验）。
