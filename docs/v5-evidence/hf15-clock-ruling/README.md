# docs/v5-evidence/hf15-clock-ruling · hotfix-15 状态栏时钟归位 + 按钮档位裁定纸（2026-12-30）

Base `rune-v5` @ `0c8c2a9`（531 lib 基线）。运行副本 `%TEMP%\v5h15\`。本目录两条线：

## 1 修复：AUDIT row 5 — status clock 右内缩 10 → 14（unit + live 双钉）

- 规格：`reference/StatusBar.module.css:8` bar `padding: 0 10px 0 12px` + `:24-29`
  `.item { padding: 0 4px }` → 最右 label 右缘距窗口边 **10+4=14**。修复前时钟是裸 `text()`
  （app.rs:10288），实测 inset **10**（Δ −4，visual-critical）。
- 落点：`row().px(statusw::ITEM_PAD_X)` 套盒（常量早已声明、从未使用），文本内层键
  `status-clock-text`。**只归位 item chrome**：pad/高度/字体随 `k.ty.ui` 不变，**D-1 未触**
  （时钟本体仍是声明过的 shell addition——参考栏没有时钟）。diff = app.rs **+80/−1** 单文件。
- 单元：`tests_h15::h15_status_clock_item_pad_right_is_14`（真 Runtime 布局矩形：label inset
  **14.0**、item 左/右 pad **4.0/4.0**、item 高 = label 行盒 20、bar 保持 **34**）+
  `h15_clock_item_pad_survives_compact`（compact bar 28 下同一 **14** 不变——inset 是 pad 数学，
  不是 bar 高度函数）。`cargo test --lib -j 2` **533 passed / 0 failed**（531 + 2）。
- 活体：`h15.py` → debug exe **2026-12-30 06:41:39** / 141,466,112 B 开 `%TEMP%\v5demo\shop-h7`
  （1440×900），`live/h15clk.tree.json` 内 `status-bar [0,866,1440,34]`、
  `status-clock [1391.15,873,38.85,20]`、`status-clock-text [1395.15,873,30.85,20]`
  → 1440 − 1426.0 = **14.0 ✓**；`results.json` **9 checks / 0 FAIL**。own pid 22736 taskkill 自尽，
  用户窗口 18760 全程未触；repin **零**（无旧测试钉过 inset 10）。
- fmt：`cargo-fmt-cur.txt` 全仓普查 + `fmt-baseline-proof.txt`（rustfmt 1.11.0-stable、仓库
  `rustfmt.toml` 经 `--config-path`）：HEAD app.rs 22 区 ↔ CUR 22 区，≥10288 的十区逐区 **+12**
  精确位移、前十二区行号纹丝不动 → **零新增 hunk**；复算脚本 `fmt_audit4.py`。

## 2 裁定纸：pr/gate 按钮 24 vs `--h-button` 28（简报编号 #7；无 kit 改动）

`button-ruling.md` 全文 = 本波第二件交付物。要点：**24 不是 shell 常量**，是 vendored kit
`ButtonMetrics::kit` 的 Regular 档（`tokens/metrics.rs:79`、`controls/actions.rs:350-355`），
`Kit::metrics.button` 覆盖钩子存在而 shell 从未使用。shell 共 **128 个渲染态 kit Button**
（`btn_census.py` 的 cfg(test)-模块感知普查；settings.rs 九枚在渲染态——:1130 的 `#[cfg(test)]`
只关一个 helper，真 `mod tests` 在 :3913）。参考分三档：28 对话框/主按钮、24 small/compact、
22 状态条（shell `BUTTON_H=22` 已对）。
- **A** 全量切 28 = audit 否决的「非一眼修复」（`.h(24)` 宿主溢出联级 + compact 档失真）。
- **B（推荐）** 分档：~60 个对话框/主操作站加 `kitbtn::dialog()`（= `.control_size(Large)`，
  kit 自带 28 档），工具条/内嵌保留 Regular；B1 铺点 → B2 dump 重采 → B3 compact 表。
- **C** 宣布密度偏离（D-83 家族）：零风险但 ~20 个用户可见对话框按钮永久 −4。
- 重钉税 ≈ **0 单元**（无测试钉 kit Button 高）+ 约 8 份活体 dump 刷新。
- **实施未在本波进行**：待用户拍板 B 之后另起波次（本波 kit / 产品码零改动）。

## 明确延期（理由核批在册，详见 `docadd.txt` 延期表）

按钮档位实施（跨 128 站机械铺点）；status item 文本行盒 20 vs 18.2（kit 字号表 lh 20 声明家族）；
popup 卡半径 8→10 统一（与 W14 chrome pass 捆绑）；badge pill 13px/left 10（kit 无 badge 图元）；
stripe compact 24 / band 半方程（W14 声明家族）。均为 kit/声明家族，非「1 常量 + 直引」安全位。

## 文件

| 工件 | 内容 |
|---|---|
| `HANDOFF-h15.md` / `docadd.txt` | worker 交付账 + v5-log 本节原稿（含架构师复验行） |
| `cargo-test-lib-baseline.txt` / `cargo-test-lib-final.txt` | **UTF-16LE+BOM 原始字节**：531/0 → **533/0** |
| `cargo-check-final.txt` / `build-debug.txt` | 0 error / 0 warning（UTF-16LE）；debug 长 mtime + 字节数 |
| `cargo-fmt-cur.txt` / `fmt-baseline-proof.txt` / `fmt_audit4.py` | 全仓 fmt 普查 + 22↔22 / +12 同构证明 |
| `h15.py` / `results.json` / `live/h15clk.tree.json` + `.script.json` + `.err.txt` | 活体主驱 + 9/0 机器账 + 原始树 dump |
| `button-ruling.md` / `btn_census.py` | 项2 裁定纸全文 + 可复算普查脚本 |

**exe 不入档**（本目录纪律：禁可重编产物）；`live/h15clk.rec/`（app 自写 recents 隔离目录）未归档——
场景由 `h15.py` 重跑自重建。cargo 日志为 PowerShell 时代产物（UTF-16LE+BOM），**原始字节传真，
不要转码**。
