# @author: yangtaiwei
# GitRune V5 开工契约（跨机续开发）

## 0. 铁律（先读）
- 验收唯一标准 = 对照参考产品 `/Applications/GitRune.app`（Tauri 0.1.39）的**同屏可测差距**，杜绝自证式验收；不删/不换旧 app，保留为对照基准。
- 架构师不写业务代码：编码一律派 code-worker subagent，任务单贴全已核实 API 与验收清单；worker 交付前自报「与参考差哪几项」；架构师亲验（cua 真窗口 + 测试原样输出，不信 worker 汇总）后才 commit。
- 协作纪律（V4 血泪）：每 1-2 个函数增量落盘、监工查询必答、30 分钟节拍；同文件组仅一个 live worker；提交一律 `git commit --no-verify`（lint-staged 会卷入无关文件）并逐文件 add、核对 `git show --stat`；文档归档用 `trash`/原样搬移，禁 `rm`。
- 禁改 `crates/ide-*`；不追 rune 新版（锁 `0519b5b2`）；不搬 CodeMirror JS（编辑器只用 `rune-kit-core::CodeEditor`）；不新增抽象、不重命名既有结构。
- 数据隔离：默认 `~/Library/Application Support/dev.gitrune.rune/`，绝不碰 `dev.gitrune.app`；**所有测试与 app 启动**均带 `GITRUNE_RECENTS_DIR=$(mktemp -d)`。

## 1. 拉代码与环境（新电脑）
git clone https://github.com/heoo0124/gitrune.git
cd gitrune
git checkout rune-v4          # 以 `git rev-parse HEAD` 和 `git status -sb` 为准，不依赖写死的 hash
git pull --ff-only origin rune-v4
# 开 V5：git checkout -b rune-v5（从 rune-v4 当前 HEAD 起）

cd apps/desktop
GITRUNE_VERSION=0.1.44 cargo build --release --bin gitrune-desktop   # 首次约 20 分钟
bash scripts/build-macos-app.sh --no-build   # → dist/GitRune-Rune.app（不入库）
cargo test --lib                             # 应 190 passed
bash scripts/t110-log.sh                     # 二进制级回归（内嵌链 9/9）
dist/GitRune-Rune.app/Contents/MacOS/gitrune-rune --version          # 应输出 gitrune-desktop 0.1.44

rune 锁在 `0519b5b2`（apps/desktop/Cargo.toml + Cargo.lock），不要更新。
若代理卡在 `git fetch rune`：把本地 rune 仓库拷到新电脑，灌进 cargo 缓存绕开网络：
git --git-dir=~/.cargo/git/db/rune-c9b805e9ed8a3730 fetch /path/to/local/rune \
  0519b5b225613cdadf1c2b1938ebe2370e6fe075:refs/commit/0519b5b225613cdadf1c2b1938ebe2370e6fe075

## 2. 跨机前提（缺一不可）
1. 旧 app 对照基准：拷贝 `/Applications/GitRune.app`（0.1.39，`dev.gitrune.app`）到新电脑 `/Applications/`，用 `cua` 实测确认版本；V5 每屏取证都要新旧并排。
2. 跨机不会自动同步的：`/tmp/v4gap/`（旧 AX dump、ms-20..29 真窗口截图、FINAL.md）在本机 /tmp，不随 git；V5 按画面重新取证到 `/tmp/v5gap/`。`apps/desktop/target/`（15G）不入库，需重编。钉钉群 `route-069cb1d2` 绑的是旧会话，新会话需重新 `im_bind` 绑定并确认机器人凭证。

## 3. 开工顺序（V5 第一步只做清单，不写业务代码）
1. 读注入面与现行基准：`AGENTS.md`（精简 V4 指南）、`docs/v4-gap.md` 终账、`docs/v4-retrospective.md`（L1-L6 与 §3 V5 起步建议）、`docs/v4-log.md`（切片验收与事故）、`docs/v4-docs-hygiene.md`（已知 2 处源码注释旧链风险）；`docs/archive/v3/` 为只读历史，勿作现行依据。
2. **做屏幕级差距清单 v2**：用 cua 实测旧 app 在当前仓库的实机画面（欢迎页/工作台/树/编辑器/Local Changes/Log 选中与 diff/Stash/Console/Worktrees/菜单/状态栏/通知，预计 20±5 屏），每屏落新旧 AX+截图到 `/tmp/v5gap/`，产出 `docs/v5-gap.md`：每屏三列「旧见 / 新见 / 差」，每条标「旧有/新无/半」，**出口=字段集 diff 为空 + 新旧并排截图**。
3. 清单交用户确认后才从清单切片实现。已知首批 9 项 V4 清单漏项（均 app.rs 呈现层、无 engine 缺口，作为清单 v2 的核对起点而非免测清单）：Log 日期列 / 真折线图 / Paths 过滤 / diff 折叠「N unchanged lines」 / 「N differences」计数 / 顶栏三下拉 / 树图标体系 / 编辑器工具行 / refs 徽标位。
4. blocked 登记模板强制三问：「清单里有没有？能不能做？为什么不做？」——kit 边界须有源码证据，不许拿边界掩盖漏项。
5. 每里程碑架构师走「用户 10 分钟动线」（开仓→浏览 log→看 diff→改文件→提交→回看）逐屏截图存档，用户截图为唯一终审。

## 4. 新 DSH 会话启动 prompt（直接贴）
我要在新电脑继续 GitRune V5 开发：仓库 <新电脑路径>/gitrune，分支 rune-v4（开 V5 从当前 HEAD 建 rune-v5）。先读 `docs/v5-start-prompt.md` 全文并严格遵守其铁律与开工顺序；第一步只做屏幕级差距清单 v2（`docs/v5-gap.md` + `/tmp/v5gap/` 新旧并排截图+AX），交我确认后才写业务代码。验收唯一标准=对照 `/Applications/GitRune.app`（0.1.39）同屏字段集 diff 为空，杜绝自证式验收。先确认钉钉群绑定与开发目标再开工。
