# hf19-focus-policy · hotfix-19 焦点政策包（STATE #7 / #5 / #8 + #16）

Commit: `rune-v5` HEAD `6fddd3a` + working tree = the 10 src files of this commit.
Baseline 555 lib tests → **561 passed / 0 failed**（+6 `tests_h19`，h16 la..lg / h17b identity /
h18 档位套件原样通过 = **零重钉**）· `cargo check --all-targets` 0e/0w · rustfmt（temp 副本协议）
10/10 IDENTICAL · debug exe 141,527,040 B @ 2026-12-30 23:03:22 · 活体 A/B **18 checks / 0 FAIL**。

## 逐项状态

| # | 面 | 状态 | 机制（cite） | 证据臂 |
|---|---|---|---|---|
| **#7** | 失焦选中态铺开 | **fixed** — 6 GATE 宿主全接线 | 宿主 `.focusable(true).tab_index(0).on_focus_within_change` + 行 `.on_press` 内 `tx.focus(host,false)`（行不可聚焦 = hf16 死线）+ 行 fill active/inactive 双道（Tree.module.css:72-78 / List.module.css:61-63） | `ta` 点击 active 双 exe 一致 · `tb` new **#e9eaee** vs old **#d0dffe**（bug 本尊）+ hf16 log identity · `ua/th` dialog inactive→click active · `ub` stash inactive |
| **#5** | 菜单 pointer-armed 行 = 选中蓝 | **fixed** — 26 entry-Vec 站点 + 全表面 **40 处** `Menu::selected_fill(bg_tree_selected)` 钉 | `menu.rs::arm_menu/arm_entries_vec` 写/清 `App.menu_armed: Option<(Rc<str>,usize)>`；render.rs:103 合流被 per-Menu 钉解耦 | `tc` armed **#d0dffe**（old **#00000000** 无道）+ PNG **#c9d8f6**（=pin+3.1% veil 逐字）· `uc` 无指针 = 无泄漏 |
| **#8** | 按压道拆分（option a，全 shell 侧） | **fixed** | theme.rs `pressed: t.bg_selected` → `t.bg_toolbar_pressed`（Button.module.css:69/:95）；补偿 = `kit.metrics.icon_button_look.active_fill = bg_toolbar_selected`（icon_button.rs:206；公开字段，零 vendored 编辑） | `tg` chip **#2a4371 → #2e4d89**（Button.module.css:101-102 aria-pressed 规格值，诚实重定价 Δ+4/+10/+24）双 exe 留账 |
| **#16** | 条带 open+hover 叠层 | **fixed**（1-liner） | app.rs stripe `.hover(if pressed { TRANSPARENT } else { bg_toolbar_hover })`（ToolWindows.module.css:271-274 无 hover 腿；stripe-hover ≡ toolbar-hover，STATE.md:90） | `td/te` new 悬停像素 == rest #cccdd0；old #bdbec1 被叠层加深（Δ45 实测）；F2 rest 道字节稳定 |

## GATE / EXEMPT 普查（#7）

| 宿主 | shell 站点 | 判定 | 依据 |
|---|---|---|---|
| project tree | menu.rs:287-311 宿主 + :372-378 fill | **GATE** | Tree.module.css:72-78 focus-within 门 |
| commit change-list | commit.rs:2166 / 行 :1982-2010 | **GATE** | CommitView.tsx:703 `<Tree>` + Tree.tsx:638 tabIndex=0（VERIFY 裁定落地） |
| dialog select_list ×5 | dialogs.rs:948-982 | **GATE** | inputDialogs `<List>` 默认 focusable（List.tsx:194）→ List.module.css:62 |
| dialog remotes | dialogs.rs:1267-1297 | **GATE**（同 `Store.focus_within` 单 flag，同屏仅一卡） | 同上族 |
| stash rows | stash.rs:776 宿主 / 行 :808-849 | **GATE** | CommitView.tsx:1204 `<List>` 无 focusable=false |
| log branches | logview.rs:189-201 宿主（本波补 tab_index=a11y 对齐） | **GATE** | GitLog.tsx:545 同一 focusable `<Tree>` |
| log files | logview.rs:956-968 宿主 | **GATE** | GitLog.tsx:2681 `<Tree>`；`.fileRow` 仅行内 chrome |
| settings sidebar | settings.rs:3597-3633 | **EXEMPT（简报误列 GATE，cite 修正）** | SettingsDialog.module.css:40-50 明文 "selection stays blue … NOT focused" ⇒ spec 即 always-active |
| branches popup ×4 | app.rs:8032/8071/8103/8206 | **EXEMPT（简报曾列 GATE，修正）** | BranchWidget.tsx:472/722 `focusable={false}` → tabindex −1 → 门永不可达 |
| new-popup | menu.rs:1295-1323 | **EXEMPT** | NewPopup.tsx:80 `focusable={false}` |
| PR rows | github.rs:3533 | **EXEMPT** | github/list/List.module.css 无选中门（STATE.md:96 实测 EXACT） |
| welcome recents | app.rs:5238/5336 | **EXEMPT** | Welcome.module.css:168 mix 道（STATE.md:87） |
| kit menubar 顶层 | — | **EXEMPT / gap** | shell 零 Menubar 消费者（menubar.rs 自道） |

## 申报缺口（诚实）

- **键盘 roving armed 索引**：kit roving focus + `focus_highlight` 为 runtime 私有
  （`MenuState` 仅 phase/open_submenu，state.rs:56-90）→ 本波 armed = pointer-only；键盘行保持
  kit 灰 `focus_highlight`（render.rs:196-199）。**h16 lg gap 就此关闭一半（指针道）**。
- `.item()` 链式构建面（welcome gear 4897 / recent 5159 / recent-group 5278 / vcs-fallback 7802 /
  conflict ×2 / diff ×3）不进 rewriter，但 `selected_fill` 已 **blanket-pin 到全部 40 个
  `Menu::new` 链头** ⇒ 无任何菜单面可回落 #8 半透明 pressed 道。
- 菜单 armed 臂架构师坐标探针未命中行（记不确）→ 由 h19 单测 + worker 活窗 tc 臂双保险覆盖。

## 事故申报

1. **PS raw-rewrite 编码事故（22:50，worker，已恢复）**：一次 PowerShell raw-string 重写把
   app.rs 整文件重编码（cp1252/cp936 回合，~590 行注释 mojibake + LF 翻转）。逻辑零损失：
   `git show HEAD:apps/desktop/src/app.rs`（848,730 B）字节还原 + 全部编辑 node 重放（锚点
   count==1 断言）→ diffstat 390/48 复原。**架构师亲扫**：全 src 无 FFFD / 无 BOM，diff 形状
   +685/−110 与账目吻合。新规矩沿用：源文件只走 node/edit，禁 PowerShell 文本回合。
2. **shift-oracle 修正（23:1x）**：首轮 results.py 仍带 hf16 时代的 `shift(spec)` 线性编码预言机，
   而 hf17a 已把 parse_hex 归位 ⇒ dump 直读**原始规格 hex**。误判 13 条后改为 identity 预言机
   → **18/0**（实测值自始即规格正确：#d0dffe/#e9eaee/#2e4d89/#2a4371）。账目 = 观测值原样，
   无事后改期望值；`live/h19results.py` 头注即修正记录。
3. `test-run1` 编译失败（2 处 `Rc<Kit>` 少 `&`）与 `check-2` 中间态 unused-import 警告**原样留档**
   （`cargo-test-lib-run1-compile-fail.txt` / `cargo-check-lib-mid-warning.txt`），终态 0e/0w 见
   `cargo-check-all-targets.txt`。

## 架构师独立复验臂

- `cargo test --lib -j 2` → **561/0** 原样重跑（`cargo-test-lib-final.txt` 为 worker 轮，同数）。
- 自建活窗双 exe A/B（`%TEMP%\v5h19lead\l19c.py`，before.exe 20:14:40 vs 23:03:22 新镜）：
  tree-row-1 选中+失焦 = new **#e9eaee**（inactive 规格道）vs old **#d0dffe** 常亮 —— flagship 臂命中。
- 菜单 armed 臂探针未命中行（记不确），按双保险申报（见上）。

## 目录内容 / 裁剪口径

- `HANDOFF-h19.md`（调查+实现逐步账）· `docadd.txt`（worker 交卷账**原样**，其末尾 `- 架构师独立复验：` 空位保持未填 —— 架构师复验段已并入 `docs/v5-log.md` 的 hf19 小节，此处不留副本）· 闸门日志
  `cargo-test-lib-{baseline,final,run1-compile-fail}.txt` / `cargo-check-{lib-run1,lib-mid-warning,lib-final,all-targets}.txt` /
  `build-debug.txt` / `before.exe.sha256.txt`（原始 PowerShell 字节，UTF-8-sig+CRLF，**不转码**）。
- `live/` = `results.json`（**18/0**）+ 驱动 `h19live.py`/`h19live2.py`/`h19live3.py`/`h19results.py` +
  `runs{,2,3}.json`（架次 exe mtime / rc / pid / wall；`never_touched:[20596]`）+ 20 个 `*.script.json` +
  20 个 `*.err.txt`（帧/GPU 账；首版 `t*` 漏抄 ua/ub/uc 六臂，本波补齐）。
- **20 棵原始 tree dump 全部转 status-keyed digest**（`live/*.tree.digest.json`，~80KB）：每份带
  `_source_sha256`/`_source_bytes`，`live/_digest-manifest.json` 全量核账（含 20 张 PNG 的 sha 账与
  两枚 exe 镜账）。brief 的 >300KB 裁剪线按 hf17a 口径放宽到**全部**树，才守住 <3MB 硬线 —— 此处申报。
- **保留判据 PNG**：`n-tc.png`（armed #c9d8f6 像素臂）· `n-td.png`/`o-td.png`（条带 hover 叠层 A/B）·
  `n-te.png`/`o-te.png`（rest 道字节同一）。其余 15 张仅留 sha 账。
- `live/shop-rem/` = A/B fixture 工作树小样（7 文件 251 B；`.git`/remote 配置/stash 不入档，
  可按 HANDOFF 步骤重建：robocopy shop-h7 + 2 remotes + `git stash push -- <pathspec>`）。
- `fmt/NOTE.txt` = rustfmt temp 副本账（2.62MB 产物不入档）。
- 两枚 exe（before.exe 141,476,864 B / post 141,527,040 B）**不入档**（可重编；sha+mtime 在 manifest
  与 `build-debug.txt`）。`__pycache__` 与 `rec-*` 隔离目录未入档。

## 换装后 release sanity（本目录 `results-release-sanity.json`，**4 checks / 0 FAIL**）

canonical release exe 换装后（**23:35:30 / 71,705,600 B / `--version` 0.5.0-alpha1**，旧 hf18 镜改名
`.2058.exe` 后删除，用户旧窗 pid **20596 仅在新窗存活后才 taskkill**），用**自属 pid** 在 release 镜上复跑：

- `r1` tree-row-1 tap → stripe-git tap（夺焦）⇒ dump fill **`#e9eaeeff`** + 同点像素 **`#e9eaee`**
  ⇒ **hf19 #7 inactive 规格道在 release 镜像里成立**（判据图 `r1-release.png`，树 `r1.tree.digest.json`）。
- `r2` `--evidence-action vcs.newBranch` ⇒ `new-branch-create`/`cancel` h 仍 **28.0/28.0**（hf18 档位存活）、
  `new-branch-dialog` scrim 仍 **`#00000029`**（hf17b 黑纱未被本波碰）、卡高 **196** 未动（`r2.tree.digest.json`）。
- 架次 `never_pids:[20596]`，own pids 22228/22596 自尽；驱动 `rel21sanity.py`，构建账 `build-release.txt`。
- **换装账**：release 镜 sha256 与两枚 png 的 sha 均在 `live/_digest-manifest.json`（exe 不入档）。
- 目录根新增本轮件：`rel21sanity.py` · `results-release-sanity.json` · `r1-release.png` ·
  `r{1,2}.tree.digest.json` · `r{1,2}.script.json` · `r{1,2}.err.txt` · `build-release.txt`
  （**本目录 1.02MB / 106 件**，仍在 <3MB 硬线内）。

## 复现

```
cargo build -p gitrune-desktop            # CARGO_TARGET_DIR=E:\rust-target -> debug 镜
$env:GITRUNE_RECENTS_DIR=<fresh rec>; .\gitrune-desktop.exe --open <repo> --size 1440x900 \
    --script n-tb.script.json --tree n-tb.tree.json --at 12 --snap n-tb.png
python live/h19results.py                 # 组账 -> results.json 18/0（identity 预言机）
```
