# GitRune rune-v3 · M4 交付说明（2026-12-17）

> 用户 14:07 在钉钉群：「等下 现有的GitRune.app应用先别给我删了 新旧都保留」→ **旧 Tauri 版 `GitRune.app` 原样保留**，新 rune 版另装为 **`GitRune-Rune.app`**，两个 app 并存。**Tauri 源码与构建缓存也不删**。

## 现在装了什么

| 位置 | 是什么 | 说明 |
|---|---|---|
| `/Applications/GitRune.app` | **Tauri 0.1.39**（旧） | **未动**：二进制 sha256 `a2b74f3b…b98208`、mtime `Nov 12 18:33` 与安装前一致；bundle id `dev.gitrune.app` |
| `/Applications/GitRune-Rune.app` | **rune 版（新）** | bundle id `dev.gitrune.rune`、可执行 `gitrune-rune`、short version `0.1.44`、build `102`（git 提交数）、58 MB、ad-hoc 签名（`codesign --verify` 通过） |
| `dist/GitRune-Rune.app`（仓库内） | 打包产物 | 由 `apps/desktop/scripts/build-macos-app.sh` 生成；被 `.gitignore` 的 `dist` 忽略，不入库 |
| `src/` `src-tauri/` `node_modules/` `target/` | Tauri 源码与缓存（4.8 GB） | **保留**（按用户指示不删 Tauri） |

## 怎么构建（全新克隆可复现）

```bash
git clone --branch rune-v3 <repo> /tmp/gitrune-fresh && cd /tmp/gitrune-fresh/apps/desktop
cargo build --release --bin gitrune-desktop      # 3m17s 干净构建（Apple M2），产物 60.6 MB
```
验收：`cargo test --lib` → **105 passed**（release 与 debug 用同一 crate）。

> ⚠️ **必须开 rune 的 `tooling` feature**（`apps/desktop/Cargo.toml` 的 rune features 里已加）：rune 的 `--tree` / `--script` headless 工具在 release 下被 `debug_assertions` 门控（`crates/rune/src/tooling/args.rs:159`）；不加 `tooling`，release 二进制会**忽略 `--tree` 直接开真窗口并挂住**（已实测）。加 `tooling` 后 release 的 `--tree` 正常（exit 0、102 elements、`warnings []`）。

## 怎么打包

```bash
cd apps/desktop
scripts/build-macos-app.sh             # cargo build --release + 打包 + ad-hoc 签名 → <repo>/dist/GitRune-Rune.app
# 或复用别处已编好的 release 二进制：
GITRUNE_RELEASE_BIN=/path/to/gitrune-desktop scripts/build-macos-app.sh
```
脚本做四件事：① `Contents/MacOS/gitrune-rune` ← `target/release/gitrune-desktop`；② `Contents/Resources/icon.icns` ← `src-tauri/icons/icon.icns`（Tauri 图标，保留）；③ `Contents/Info.plist`（`dev.gitrune.rune` / `GitRune Rune` / `gitrune-rune` / `CFBundleDocumentTypes` 文件夹）；④ `codesign --force --deep --sign -` 并 `--verify`。
注意：**rune 应用没有 `--version`**（会忽略未知参数开窗口挂住）——验证请用 `--open <repo> --tree <json> --size 1200x800`。

## 怎么安装（并存）

```bash
ditto dist/GitRune-Rune.app /Applications/GitRune-Rune.app
codesign --verify /Applications/GitRune-Rune.app
open -a /Applications/GitRune-Rune.app --args --open <repo>     # 真窗口
/Applications/GitRune-Rune.app/Contents/MacOS/gitrune-rune --open <repo> --tree /tmp/t.json --size 1200x800   # headless 验证
```

## M4 验收记录（2026-12-17 14:25）

- **T-401 全新克隆可构建**：`git clone --branch rune-v3 . /tmp/gitrune-m4-fresh`（HEAD `9c6dfe8`，工作区 0 改动）→ `cargo build --release --bin gitrune-desktop` → `Finished release profile in 3m17s`，`EXIT=0`，产物 60,641,968 字节 → `--open repo --tree` exit 0、`title GitRune`、`warnings []`、102 elements、`workbench-root`/`pane-center` 在树。release `--tree` 帧耗 p99 11.6 ms（比 debug 快，无 over-budget）。
- **T-402 打包**：`dist/GitRune-Rune.app` 58 MB；plist `dev.gitrune.rune` / `gitrune-rune` / `0.1.44` / build `102`；`codesign -dv` → `Identifier=dev.gitrune.rune  Format=app bundle with Mach-O thin (arm64)  Signature=adhoc`；bundle 内二进制 `--tree` exit 0、102 elements、warnings `[]`。
- **T-403 并存安装**：`ditto` → `/Applications/GitRune-Rune.app`；`codesign --verify` valid；`--tree` exit 0；`open -a /Applications/GitRune-Rune.app --args --open <repo>` → 进程 `GitRune-Rune.app/Contents/MacOS/gitrune-rune --open …` 跑起来（4 秒后确认存在，随后 kill 清理）。旧 `/Applications/GitRune.app` 二进制 sha256 `a2b74f3b01df525048fe1d6c96d71ecb2a7ac471ee0fb6130311687a99b98208`、mtime `Nov 12 18:33:15 2026` **与安装前一致**。`ls /Applications | grep -i gitrune` → `GitRune-Rune.app` 与 `GitRune.app` 并存。
- **T-404 删 Tauri：取消**（用户 14:07 指示「新旧都保留」）——`src/`、`src-tauri/`、`node_modules/`、`target/` 未删。
- **T-405 本文档**。

## 怎么回滚

- 旧版：`open -a /Applications/GitRune.app`（一直在，从未改动）。
- 新版：直接 `rm -rf /Applications/GitRune-Rune.app`（只删新 app；不动旧 app，不动仓库）。

## 已知边界（如实记）

- 新 app 为 **ad-hoc 签名**（本机可用；分发到别的 Mac 需开发者签名/公证）。
- rune 版 release 启用了 rune `tooling` feature（为了 `--tree`/`--script` 验收能力）；体积 60.6 MB（内含 headless 工具）。
- 未做 `.dmg`/更新器；未做公证；未在别的 Mac 上验证。
- 功能边界见 `docs/v3-m1-log.md`（M3 边界：无独立 Rebase 菜单入口、shelf 文件级未接 UI、PR 只列不改；R-10：CodeEditor 不虚拟化，2 万行可开可滚，滚动帧耗 debug ~120ms）。
- 构建缓存现状：`apps/desktop/target`（debug 16 GB + release ~1.2 GB）、根 `target/` 4.8 GB（Tauri）、`~/.cargo` 2.2 GB、`/tmp/gitrune-m4-fresh` 1.2 GB 临时克隆（可删）。清理与否由用户决定。
