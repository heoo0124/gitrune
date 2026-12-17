# rune-v3 · M4 交付契约（架构师，2026-12-17 14:08）

> M0/M1/M2/M3 已完成（`docs/v3-m1-log.md`）。`docs/v3-plan.md` §M4：**「全新克隆可构建 → 打包 `.app` → 替换安装 → 最后删 Tauri」**。
> 用户 11:48 已授权连续推进到完成；用户在意成本（曾问唤醒频率/构建缓存占用），M4 不再派太多子 Agent，由架构师直接做发布工程。

## 任务

| ID        | 任务               | 验收（T1）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| --------- | ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **T-401** | 全新克隆可构建     | `git clone --branch rune-v3 <repo> /tmp/gitrune-m4-fresh` → 在 fresh clone 的 `apps/desktop` 下 `cargo build --release --bin gitrune-desktop` 成功（无本地未提交文件依赖）；产物 `target/release/gitrune-desktop` 存在且 `--version`/`--tree` 能跑                                                                                                                                                                                                                                                                                                                                                                                                     |
| **T-402** | 打包 `GitRune.app` | 以 release 二进制 + `src-tauri/icons/icon.icns` + Info.plist（`dev.gitrune.app`，`CFBundleExecutable=gitrune`）在 `dist/GitRune.app` 打出 `.app`；`ad-hoc codesign`；`dist/GitRune.app/Contents/MacOS/gitrune --open <repo> --tree` 能出树；`du -sh` 记录体积                                                                                                                                                                                                                                                                                                                                                                                          |
| **T-403** | 替换安装           | 备份旧 `/Applications/GitRune.app`（Tauri 0.1.39）→ `~/Library/Application Support/GitRune-backup-tauri-0.1.39/`（或 `/tmp`？**要持久**→ 放 Application Support）；`ditto` 新 `.app` 到 `/Applications/GitRune.app`；`codesign --verify` + 启动验证（`open -a /Applications/GitRune.app` 进程起来 / 直接跑二进制 `--tree`）；记录替换前后 `gitrune` 二进制 sha256                                                                                                                                                                                                                                                                                      |
| **T-404** | 最后删 Tauri       | 确认 T-403 新 app 可用**之后**：删 Tauri 版源码（`src/` `src-tauri/` `node_modules/` `package.json` `pnpm-lock.yaml` `pnpm-workspace.yaml` `vite.config.ts` `tsconfig*.json` `index.html` `knip.ts` `wit/` `public/` `languages/` `fixtures/` `e2e/` `perf/` `scripts/`（根级，Tauri 的）`playwright.config.ts`）与 `target/`（4.8 GB）；**保留** `apps/desktop`（rune 版）、`crates/`（引擎，ide-vcs 等仍被 apps/desktop 依赖）、`docs/`、`Cargo.toml`/`Cargo.lock`（根 workspace 里 Tauri 依赖会被删 → 根 `Cargo.toml` 需相应改或保留仅 crates 的 workspace；`cargo metadata` 不报错即可）。commit 记录；**若任何一步不确定 → 停并问用户**（不可逆） |
| **T-405** | 交付文档           | `docs/v3-m4-delivery.md`：怎么构建、怎么打包（脚本 `scripts/build-macos-app.sh` 或写入文档）、装在哪、备份在哪、已知边界、如何回滚（从备份恢复）；`docs/v3-m1-log.md` 追加 T-401…T-405 记录                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

## 纪律

- 铁律：①不信「应该可以了」②只认 T1（磁盘/git/进程）与 T2③跑偏即停回滚④**删 Tauri 是最后一步**⑤改了必 commit。
- 颜色/菜单/编辑器锁不变（H1~H10）；`crates/ide-*` 不改。
- 每个任务完成：commit + 钉钉群进度（`/tmp/gitrune_dt_send.sh`）。

## 用户指令变更（14:07，钉钉群）

> 「等下 现有的GitRune.app应用先别给我删了 新旧都保留」

**覆盖 §M4 的「替换安装 → 最后删 Tauri」**：

- **T-403 改为「并存安装」**：旧 `/Applications/GitRune.app`（Tauri 0.1.39）**原样保留、不替换、不删**；新 rune 版装为 `/Applications/GitRune-Rune.app`（独立 bundle：`CFBundleIdentifier = dev.gitrune.rune`、`CFBundleName = GitRune Rune`、可执行 `gitrune-rune` 或保持 `gitrune`），两个 app 并存。
- **T-404 取消**：**不删 Tauri**（`src/`、`src-tauri/`、`node_modules/`、`target/` 4.8 GB 全部保留）。构建缓存是否清理由用户决定。
- T-401（全新克隆 release 构建）、T-402（打 .app）、T-405（交付文档）不变。
