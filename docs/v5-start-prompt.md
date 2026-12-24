# @author: yangtaiwei
# GitRune 跨机开工 prompt（新电脑继续 V4/V5 开发）

## 1. 拉代码
git clone https://github.com/heoo0124/gitrune.git
cd gitrune
git checkout rune-v4          # HEAD 28ee752；若开 V5 从此处建 rune-v5
git status -sb                # 应显示 [origin/rune-v4]

## 2. 构建与验证（macOS，首次约 20 分钟）
cd apps/desktop
GITRUNE_VERSION=0.1.44 cargo build --release --bin gitrune-desktop
bash scripts/build-macos-app.sh --no-build   # → dist/GitRune-Rune.app
cargo test --lib                             # 应 190 passed
bash scripts/t110-log.sh                     # 二进制级回归（内嵌链 9/9）

rune 锁在 0519b5b2（apps/desktop/Cargo.toml + Cargo.lock），不要更新。
若新电脑代理卡在 git fetch rune：把本地 rune 仓库拷过去，灌进 cargo 缓存绕开网络：
git --git-dir=~/.cargo/git/db/rune-c9b805e9ed8a3730 fetch /path/to/local/rune \
  0519b5b225613cdadf1c2b1938ebe2370e6fe075:refs/commit/0519b5b225613cdadf1c2b1938ebe2370e6fe075

## 3. 两个必须项
1. 旧 app 对照基准：把旧 /Applications/GitRune.app（0.1.39）拷到新电脑 /Applications/，不删不换。
2. 数据隔离：测试/启动带 GITRUNE_RECENTS_DIR=$(mktemp -d)；默认目录 ~/Library/Application Support/dev.gitrune.rune/，绝不碰 dev.gitrune.app。--version 应输出 gitrune-desktop 0.1.44。

## 4. 新 DSH 会话启动 prompt（直接贴给新会话）
继续 GitRune V4/V5 开发，仓库 <新电脑路径>/gitrune，分支 rune-v4（HEAD 28ee752，若开 V5 从此处建 rune-v5）。先读 AGENTS.md、docs/v4-gap.md 终账、docs/v4-retrospective.md（V5 起步方案）。验收唯一标准=对照 /Applications/GitRune.app（0.1.39）的同屏可测差距，按画面枚举清单、出口=字段集 diff 为空+新旧并排截图，杜绝自证式验收。架构师不写业务代码，派 code-worker 贴全任务单，亲验+git commit --no-verify+日志；禁改 crates/ide-*、不追 rune 新版（锁 0519b5b2）、不搬 CodeMirror、不删/换旧 app；测试带 GITRUNE_RECENTS_DIR 临时目录。先确认钉钉群绑定与开发目标再开工。

## 5. 不会自动跟过去的
- /tmp/v4gap/ 证据在本机 /tmp，不随 git 同步；V5 按画面重做时重新取证到 /tmp/v5gap/。
- 钉钉群 route-069cb1d2 绑的是本会话，新会话要重新 im_bind 绑定并确认机器人凭证。
- 15G apps/desktop/target/ 缓存不入库，新电脑需重编一次。
- 本机运行中的 0.1.44 窗口与代码同步无关，新电脑自行启动。
