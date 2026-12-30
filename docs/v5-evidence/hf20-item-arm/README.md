# hf20-item-arm · hotfix-20 菜单 armed 覆盖补全（.item 弹层收尾）证据

仓库 `E:\AIProjects\gitrune` rune-v5，基线 HEAD `7dfa170`（hf19 提交）· 基线 **561** lib 测试 → **563/0**。
本目录 = lead-verified 交件的永久归档（temp 不是证据的家 · 见上级 README 的 LOSS REGISTER）。

## 本波一句话

hf19 把菜单 pointer-armed 蓝接进了 **26 个 entry-Vec 站点**，但 9 个 **`.item()` 链式**弹层
只吃到了 `selected_fill` 兜底钉、拿不到**逐行 armed**（指针进哪行哪行亮）。本波把它们全部
转写进同一条带：新 `menu.rs::ArmEntry` + `arm_menu_keyed(...)` 复用 hf19 的 `arm_entries_vec`
（**单一实现，零复制**），链位、kit `sep{index}` 位置键、`separator_keyed` 显式键三者字节级等价。

## 9 站点（普查 @7dfa170；hf19 handoff 行号 +20 左右，已重新定位）

| # | 站点 | host key | 为何未 armed | 转写机制 |
|---|---|---|---|---|
| 1 | app.rs:4911 welcome 齿轮 | `welcome-gear-menu` | 5×.item + 2×separator_keyed 链 | `Vec<ArmEntry>` + `arm_menu_keyed`（SepKey 保留 `gear-menu-sep-N`） |
| 2 | app.rs:5169 recent 项目菜单 | `recent-menu-{row}` | 6×.item（含 aria-disabled 行 + Move-to-Group submenu 父行）+ 2 keyed sep + 条件 `.open(true)` | 同上；`.open(true)` 留在 helper **之后**（chain 等价） |
| 3 | app.rs:5288 recent 组菜单 | `recent-group-menu-{row}` | 3×.item + 1 无名 `.separator()` | 同上（无名 sep 走位置键 `sep2`） |
| 4 | app.rs:7820 vcs-fallback | `vcs-fallback-menu` | 3×.item 链 | 同上 |
| 5 | app.rs:12658 diff 齿轮 | `{prefix}-gear` | 条件/循环 .item + 3 无名 sep + aria-disabled 行 | 同上（gear_entries 循环 push，位置逐条核对） |
| 6 | app.rs:12719 diff ignore 弹层 | `{prefix}-ignore-menu` | for-loop .item | 同上（collect Row） |
| 7 | app.rs:12738 diff highlight 弹层 | `{prefix}-highlight-menu` | for-loop .item | 同上 |
| 8 | conflict.rs:2676 merge Compare | `merge-compare-menu` | for-loop .item ×6 | 同上（`items.iter().map` → Vec） |
| 9 | conflict.rs:2695 merge Settings | `merge-settings-menu` | 1×.item | 同上 |

改动面：app.rs **+331/−161** · menu.rs **+54/0**（纯增量）· conflict.rs **+35/−13**（+ `mod tests_h20` ×2 在 app.rs 尾部）= diffstat 420+/174−，零 untracked。

## 普查修正（与 hf19 GAP 清单的出入 · 诚实账）

- 行号漂移：4897→4911 / 5159→5169 / 5278→5288 / 7802→7820 / 12611·12672·12693→12658·12719·12738（hf19 自身改动所致）。
- **app.rs:10836 `nav-empty`「Nothing here」不是缺口**：该面宿主 10838 早已走 `arm_menu`，占位行 aria-disabled 永不 hover（与参照 non-selectable 行一致）→ 零改动（hf19 清单误列）。
- **github.rs / dialogs.rs 今日 `Menu::new` 均 0 站点**（grep 复核）→ 「跨文件」预期为空。
- conflict 两处形状未变，照常纳入。

## helper 设计（kit 事实驱动）

- `MenuEntry` = Item/Separator/Label/Custom（mod.rs:66-73）；`separator_keyed` 按 `entries.len()` 记键（mod.rs:187-194）⇒ 转写**必须逐位保序**（含分隔符占位），默认键 `sep{index}` 与显式键才字节不变。
- `MenuItem` 无 Clone，`arm_entries_vec` 消费 Box ⇒ `ArmEntry::Row(MenuItem)` 按值携带。
- **不加 `on_toggle_tx`**：kit `Menu::toggle` 是单槽 Option（mod.rs:205/290），会踩掉站点自带的行内 `on_toggle`（recent_menu_row / group_menu_row 赋值）；面隔离改由 host key 承担（live rec 场景 + 单测证实）。
- `arm_menu_keyed` 同时施加与 `arm_menu` 相同的 pin + `on_close_tx` 清除；`arm_menu` 本体未动。

## 门禁

| 门 | 结果 | 本目录文件 |
|---|---|---|
| `cargo test --lib -j 2` | **563 passed / 0 failed**（561+2，49.88s；h19/h16/h17b/h18 旧带原样通过 = 零 repin） | `cargo-test-lib-final.txt` |
| `cargo check --all-targets` | **0 error / 0 warning**（exit 0） | `cargo-check-all-targets.txt` |
| rustfmt（temp 副本，hf17b 规程） | 漂移行数 HEAD==WT：app **352→352**（零新增）、menu **17→17**、conflict **27→21**（本仓库 HEAD 即非规范，42 条系 hf19 pin 单行惯例） | `fmt/NOTE.txt`（产物不入档，逐件 sha 账） |
| build debug | gitrune-desktop.exe 141,549,056 B @**2026-12-31 00:24:35** | `build-debug.txt` |
| before.exe 快照（FIRST ACTION） | 23:03:22 hf19 构建 / 141,527,040 B / sha `A69F050E…7370` | `before.exe.sha256.txt`（原始 PowerShell 字节，UTF-8-sig+CRLF，**不转码**） |
| app.rs pre-edit 基线 | 867,077 B / sha `22d071cb…494c3`（== `git show HEAD:…app.rs`） | `app.pre-edit.sha256.txt`（bulk 不入档，git blob 可复现） |

**本波无 release build / 无换装**：hf20 与下一波合并发布（release 镜仍是 hf19 23:35:30 版）。

## 活体 A/B（welcome 路由 · 轻档 · `live/results.json` **10 checks / 0 FAIL**）

before.exe 23:03:22 vs 新构建 00:24:35，light 板，自有 PID×5 全部自然退出，**`never_touched:[13192]`**（用户窗口全程存活未触）：

- gear 链 pos-3（keyed sep-1 之后）行：新 **`#d0dffe`**（armed pin）vs 旧 **`#00000000`**（`.item` 面无 armed 道 —— bug 实证）。架构师自建活窗另走 **About 行**独立命中同一规格蓝（`docs/v5-log.md` hf20 §架构师独立复验）。
- gear PNG 采样像素 **`#c9d8f6`** == pin + kit 3.1% hover veil（hf19 tc 同式恒等）→ 判据图 `n-gear.png`（目录根）。
- 其余 4 齿轮行 bare = **单行武装、无泄漏**；`n-gleave` 架次 = leave 后回 bare（清除道 live 证据）。
- `gear-menu-sep-1/-sep-2` 键挂载（转写位置等价 live 证据）。
- recent 菜单 reveal pos-2：新 `#d0dffe` vs 旧 bare；move pos-5 bare（无 dual-arm）；`recent-menu-0-sep-1` 动态 keyed 挂载。
- 首轮 6 FAIL 全为 oracle 书写错误（BARE 常量取错 alpha 形态 + PNG 采样落在文字像素）；**观测值自始全部规格正确**，改预言机后 10/0 —— hf19 lesson 的复刻，已在 `HANDOFF-h20.md` §Gates 申报。

## 残留缺口（诚实申报 · 与 hf19 同性质，随 W14 chrome pass）

- **submenu 子面**（recent Move-to-Group 等）：子 Vec 随 `.submenu_entries` 进 kit 内部 `open_submenu` 渲染，父行已 armed、子行未过 helper。
- **键盘 roving 索引**：runtime 私有（`MenuState` 仅 phase/open_submenu）⇒ 本道 pointer-only，键盘行保持 kit 灰 `focus_highlight`。
- **kit menubar 顶层带**：shell 不建 Menubar（零消费者）。
- **EXEMPT 维持**：branches-popup（Custom-only 面板，hf19 判定）、menubar；nav-empty 占位行（见普查修正）。

## 目录内容 / 裁剪口径

- `HANDOFF-h20.md`（worker 逐步账：快照 / 普查 / kit 事实 / 实现 / 门禁 / 残留）· `docadd.txt`（交卷账**原样**，含其末尾空的 `- 架构师独立复验：` 占位；架构师复验段已并入 `docs/v5-log.md` hf20 小节，此处不留副本）· 闸门日志 `cargo-test-lib-final.txt` / `cargo-check-all-targets.txt` / `build-debug.txt` / `before.exe.sha256.txt` / `app.pre-edit.sha256.txt` / `fmt/NOTE.txt`。
- `live/` = `results.json`（10/0）+ `runs.json`（架次：双 exe mtime、5 pid、rc、wall、`never_pids`）+ 驱动 `h20live.py`（架次编排）/ `h20results.py`（组账判定）+ 转换脚本 `_mkdigest.py` + `_digest-manifest.json`（全量核账）。
- **5 棵原始 tree dump 全部转 status-keyed digest**（`live/*.tree.digest.json`，~14KB；每份带 `_source_sha256`/`_source_bytes`，manifest 含 5 张 PNG 的 sha 账）——判据键：`gear-menu-*`、`recent-menu-0-*`、`recent-row-*-menu`、`welcome-gear`、`welcome-brand`。原始 dump / 非判据 PNG 不入档（run 产物，%TEMP% 留存），**>300KB 线按 hf17a/hf19 口径放宽到全部树**才守住 <3MB 硬线。
- **保留判据 PNG**：`n-gear.png`（armed `#d0dffe` + 像素臂 `#c9d8f6`）。其余 4 张仅留 sha 账。
- `fixture/rec-*/` = 5 个隔离运行目录的小样（各 `recent.json` + `settings.toml`，可按下述步骤重建；harness 写死的 `C:/h20-live/{alpha,beta}` 为**不存在的路径** ⇒ maybe_reopen_last=false ⇒ 进程留在 Welcome，无需真仓）。
- 两枚 exe（before 141,527,040 B / post 141,549,056 B）**不入档**（可重编；sha + mtime 见 manifest 与 `build-debug.txt`）。

## 复现

```
cargo build -p gitrune-desktop            # CARGO_TARGET_DIR=E:\rust-target -> debug 镜（00:24:35 形状）
# fresh recents 目录：recent.json 放两条**不存在**的路径（C:/h20-live/alpha|beta）
#   -> maybe_reopen_last=false => 进程停在 Welcome；settings.toml = [appearance] theme="light"
$env:GITRUNE_RECENTS_DIR=<fresh rec>
.\gitrune-desktop.exe --size 1440x900 --at 5.8 --fps 240 \
    --script live/n-gear.script.json --tree n-gear.tree.json --snap n-gear.png   # 新镜 gear 臂
# 同一 script 换 exe 指向 %TEMP%\v5h20\before.exe（23:03:22 hf19 镜）= o-gear 对照臂
python live/h20results.py                 # 组账 -> results.json 10/0
```
（编排即 `live/h20live.py`：5 架次、自有 PID、`never_pids:[13192]`；`live/fixture/rec-*` 为其 seed 小样。）
