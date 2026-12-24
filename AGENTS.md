# GitRune — contributor guide (V4 / rune)

当前分支 `rune-v4`（基线 `41ee65d`），桌面壳为 **Rune**（`apps/desktop/`，独立 Cargo workspace，锁 `rune` rev `0519b5b2`）。旧 Tauri 0.1.39 版 `/Applications/GitRune.app` 保留为对照基准，不删不换。

## 关键事实
- 源码：`apps/desktop/src/{main,lib,app,engine,menu,settings,theme}.rs`；`app.rs` 承载 UI 与路由，`engine.rs` 是唯一 git/文件门面。
- 数据隔离：默认 `~/Library/Application Support/dev.gitrune.rune/`；`GITRUNE_RECENTS_DIR` 覆盖；测试/运行必须带临时目录，绝不碰 `dev.gitrune.app`。
- CLI：`--version` 输出 bundle 版本（由 `scripts/build-macos-app.sh` 注入 `GITRUNE_VERSION`）；release 默认带 `tooling`（`--tree`/`--script` 可用）。
- 构建：`cd apps/desktop && GITRUNE_VERSION=0.1.44 cargo build --release --bin gitrune-desktop`；打包 `bash scripts/build-macos-app.sh --no-build`（产物 `dist/GitRune-Rune.app`，不入库）。
- 验收：`cd apps/desktop && cargo test --lib`（当前 190 passed）；`scripts/t*.sh` 为二进制级回归；验收标准是**对照旧 app 的可测差距**，不是脚本自证。

## 铁律
- 不改 `crates/ide-*`；不追 rune 新版；不搬 CodeMirror JS（编辑器只用 `rune-kit-core::CodeEditor`）。
- 提交一律 `git commit --no-verify`（仓库 lint-staged 会重排无关文件），逐文件 `git add`，提交后核对 `git show --stat`。
- 新需求先查 `docs/v4-gap.md` 与 `docs/v4-retrospective.md`；差距清单按"画面"枚举，出口=字段集 diff 为空 + 新旧并排截图。

## 文档入口
- `docs/v4-gap.md` — 差距清单与终账；`docs/v4-retrospective.md` — V4 复盘与 V5 起步；`docs/v4-log.md` — 切片验收与事故记录；`docs/v3-retrospective.md` — V3 失败复盘；`docs/archive/v3/` — V3 归档（只读历史）。
