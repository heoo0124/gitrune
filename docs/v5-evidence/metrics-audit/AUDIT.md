# V5 Metrics-Conformance Audit — shell geometry/typography vs reference spec
**Repo** `E:\AIProjects\gitrune` @ `rune-v5` HEAD `448ce90` (tree clean at start; read-mostly).
**Exe (audit, pre-fix):** `E:\rust-target\debug\gitrune-desktop.exe` mtime **2026-12-30 01:11:16**
(141,459,456 B, GITRUNE_VERSION=448ce90, fresh `cargo build -j 2`, CARGO_TARGET_DIR=E:\rust-target).
**Exe (post-fix rebuild):** same path, mtime **2026-12-30 02:50:30** (GITRUNE_VERSION=448ce90+audit).
**Harness:** `%TEMP%\vmetrics\` (own-PID taskkill only; user window 9384 never touched; fresh
GITRUNE_RECENTS_DIR per scenario; demo `%TEMP%\v5demo\shop-h7` pristine + seeded copies
`shop-m12b` (merge → graph lanes) / `shop-m12s` (2 stashes) / `shop-m12c` (conflict state);
post-fix verification in `%TEMP%\vmetrics-post\`). 15 dumps, 1440×900, scale 2.0, Islands Dark.
**Machine ledger:** `audit.json` (this dir). 107 checks → **79 exact · 4 minor · 13 known-declared ·
7 visual-critical (3 fixed this pass, 4→ triage)**.

## Oracle (spec sources, sampled cites — full cite per row in audit.json)
tokens.css: `--h-titlebar` 40 **:254** · `--h-header` 40 :259 · `--h-tab` 28 :261 · `--h-row` 24 :262 ·
`--h-statusbar` 30 :264 · `--h-field` 28 :265 · `--stripe-icon-button` 30 :257 · `--stripe-outer-padding`
4 :258 · `--island-gap` 6 :334 · `--island-radius` 10 :335 · `--fs-ui` 13 :246 / `--fs-small` 12 :247 /
`--fs-tiny` 11 :248 / `--lh-code` 22 :251 · `--w-project-panel` 240 :323 · `--radius-popup` 8 :268 ·
`--radius-popup-large` 10 :269 · `--radius-dialog` 10 :270 · compact block **:1452-1461**.
Component CSS: StatusBar.module.css:3 `calc(--h-statusbar+4)`=34 · ToolWindows.module.css:164 stripe
width, :171 gap, :257 min-h 44, :186 named gap 4 · Notifications.module.css:4-5 right 78 / bottom
`calc(--h-statusbar+16)` · Feedback.module.css:121-127 toast 340 / pad 14·34 / radius 10 ·
Tabs.module.css:9/:15/:20/:34-36/:93 · Tree.tsx:39 24 · GitLog.module.css:52/:181/:262/:268/:274 ·
GitLog.tsx:128-129 ROW/LANE + :2305 `width*LANE` · DiffEditor.module.css:13/:54/:236 ·
dialogs.tsx:93 promptText **width 420** · conflictsUi.tsx:99 600 · changeOps.tsx:347 440 ·
SettingsDialog.tsx:211 980 / :13 240 · Button.module.css:9 28. g-data rows cited where they carry the
cite chain (g02 idx0/45/46/55/95, g09, g19, g21 idx13+41 …).

## Defect ranking (measured on the pre-fix exe; Δ = measured − spec)
| # | Δ | Surface / element | Spec (cite) | Measured | Status |
|---|---|---|---|---|---|
| 1 | −60 | dialogs / New Branch card width | 420 (dialogs.tsx:89-93 promptText; g21 idx13+41 — branchOps.ts:173 opens promptText) | 360 (app.rs:11322) | **FIXED** → 420, test `ma_new_branch_card_is_prompt_dialog_width`, live p6nb dump 420.0 |
| 2 | −30 | diff / split divider absent | 30 (DiffEditor.module.css:233-236 .cm-diffDivider; diff.rs:231 DIVIDER_W=30 exists in the MODEL) | 0 — the rendered split paints L/R panes flush (app.rs split rows: label halves 557/557 of 1114, no divider child; `DIVIDER_W` only used by `diff::split_layout` which the view doesn't call) | triage: add the 30px divider column + arrows lane (W6/D-? family) |
| 3 | −10 | diff / toolbar height | 40 (--h-header, DiffEditor.module.css:13; g10 idx0) | 30 (app.rs:11719 TOOL_H) | triage: one constant `.h(40)` + button-row centring check |
| 4 | −8 | log / rows left padding | 8 (GitLog.module.css:176-185 `.row padding: 0 8px`) | 0 (logview.rs:542-552 row has `.pr(8)` but no `.pl(8)`; graph cell x = row x) | triage: `.pl(8.0)` — shifts lane paint x by 8; lane cites (x=7+14·lane inside cell) stay valid |
| 5 | −4 | status / clock right inset | 14 (bar pad-right 10 + item pad 4, StatusBar.module.css:8/:24-29) | 10 (status-clock drawn as raw `text()`, no `.item` pad wrapper, app.rs:10284) | triage: wrap right items in 4px pad |
| 6 | −4 | balloon / stack bottom | 854 = 900 − (30+16) (Notifications.module.css:5 + tokens 264) | 850 (anchor used the 34px BAR_H rect) | **FIXED** → anchor BAR_H−4, test `ma_balloon_bottom_lands_on_the_spec_line`, live p8 dump 854.0 |
| 7 | −4 | tabs / inter-tab gap | 2 (Tabs.module.css:20 .scroller gap) | 6 (editor.rs TAB_GAP — old value was the tabButton INNER gap :61) | **FIXED** → 2.0, test `ma_editor_tab_gap_is_2px`, live p1 dump 2.0 |
| 8 | −5 | diff / code line height | 22 (--lh-code, cm.ts:326 + tokens 251; g10 rows) | 17 (app.rs:11717 ROW_H — self-rendered diff rows, V6-era compact density; no declaration found in D-1..D-82 / hotfix sections) | triage: 22 restores the spec (rows +29% height) — needs W6 owner call; possibly declare instead |
| 9 | −2 | git/commit tabs / strip+tab band | strip 28 + tab 22 (Tabs.module.css:15/:34-36, variant="compact", GitLog.tsx:173, CommitView.tsx:143) | 30 + 24 (commit.rs:3262/3315/3270/3328) | triage: 4-constant band (exceeds the 3-fix cap; not touched) |
| 10 | −2 | dialogs/balloon card radius | 10 (--radius-dialog 270 / --radius-popup-large 269; titled centered Dialog = window chrome, Dialog.tsx:231) | 8 (theme::radius_popup everywhere) | declared family (uniform card model, hf6 pass) — systemic radius swap candidate |
| 11 | −1.2 | stripes-named / label line-box | 13.2 (11 × 1.2, ToolWindows.module.css:292) | 12 (k.ty.small lh) | minor/kit scale note |
| 12 | −2 | balloon / body font | 13 (Feedback.module.css:171 .toastBody inherits --fs-ui) | 11 (k.ty.small) | minor: 1-constant change, but balloon body wrapping was tuned at 11 (hf6 screenshots) → re-verify before flipping |
| 13 | +1 | tree / icon→label gap | 4+2=6 effective (Tree.module.css:50 gap 4 + .icon margin-right 2) | 5 (ROW_GAP=5, tree.rs:668 — its own doc-comment says "row gap 4" while setting 5.0) | minor + **doc contradiction** in tree.rs:650 |

## Measured-EXACT headline rows (79 total, selection)
titlebar 40 / frame y 40 / captions 46×40 · status bar 34 @866 (compact 32/28 ✓ matches
tokens:1452/1458+4) · stripe buttons 30, pitch 40 (gap 10 = titlebar−icon ✓), first top +5 ✓ ·
named band 56/44/gap 4 ✓ (vs ToolWindows.tsx:148 STRIPE_DEFAULT=56 — **tokens.css:343's 58 is only
the unset-var fallback, the TSX always sets it; the shell's "34/56" family is right, the W7 brief
line "stripes 34/56 named" matches shell=56, not the CSS default 58**) · island radius 10 ✓ ·
tree rows 24/pitch 24, indent 4+20·depth ✓ (hf8 table re-verified) · tab strip 40 / tab 28 / radius
6 / close slot 20 ✓ · commit toolbar 32 / header 40 / rows 24 / checkbox 14 / chevron slot 16 ✓ ·
log rows 26/pitch 26, filters 32, cols 130/120/72, lanes 14 ✓ · console bar 28, lines 12/18 ✓ ·
stash toolbar 32 / rows 22 ✓ · worktrees bar 28 / rows 24 ✓ · settings 980×720 / sidebar 240 / rows
24 / field 28 ✓ · dialogs: conflicts 600 ✓, stash 440 ✓, field 28 ✓ · balloons: w 340, right 1362
(=W−78) ✓, pad 14 ✓, title x 40 (14+16+10) ✓, close 8/8 ✓, gaps 4/14 ✓.

## Known-deviation cross-check (not re-flagged)
D-1 clock kept (row measured, declared; **v5-log:143 "bar 34 vs 30 NOTE" is stale** — CSS is
calc(30+4)=34 and the shell matches exactly); D-58/D-24-style in-app card hosts + uniform radius-8
popup chrome (hf6 pass); compact stripe 30≠24 (declared "W14 chrome pass", app.rs stripe_handle);
stripe band half-equation 34+6 vs 40 (hf3a/hf4/hf8 ledgers pin 34; grid x=40/1400 verified this run);
graph cell +4 slack (logview.rs:600); kit type-scale lh 20 vs CSS 18.2 (theme.rs:496) — systemic,
affects every label box +1.8px, no clipping seen (rows ≥ 22); badge = count-text not 13px pill
(kit has no badge primitive, hf8 B-table); font family Inter→Segoe UI (no bundling) — text EXTENTS
are audit noise, line boxes comparable.

## Fixes applied (3 of 3 cap; each = single constant + test)
1. `editor.rs` TAB_GAP 6.0→2.0 — `ma_editor_tab_gap_is_2px` (real Runtime, laid-out gap).
2. `notifview.rs` balloon anchor `BAR_H(-COMPACT)` → `−4.0` (non-compact 30, compact 24 =
   --h-statusbar tokens:264/:1458) — `ma_balloon_bottom_lands_on_the_spec_line` (bottom==854).
3. `app.rs` new-branch card `.w(360)`→`.w(420)` — `ma_new_branch_card_is_prompt_dialog_width`.
Gates: `cargo test --lib -j 2` **519 passed / 0 failed** (516 baseline + 3);
`cargo check --all-targets` **0 error / 0 warning** (Finished); rebuild mtime 02:50:30; post-fix live
dumps: gap **2.0**, stack bottom **854.0**, card **420.0** (`%TEMP%\vmetrics-post\p1/p8/p6nb`).
Candidate commit files: `apps/desktop/src/{editor.rs,notifview.rs,app.rs,commit.rs(untouched
net: reverted band experiments),tests in app.rs}` → actual diff = app.rs (+~85: w 420 + test module),
editor.rs (TAB_GAP), notifview.rs (anchor). NO git writes, NO commits (audit discipline).

## Can't measure headlessly (honest rows)
hover/pressed-state geometry · balloon fade animation · scrollbar-lane px (kit-owned draws) ·
PR list 49px rows (gh shim deliberately absent — source-only: github.rs:2776 == ListPanel.tsx:28) ·
graph stroke coordinates inside Shape (unit-tested lane_x instead) · diff collapse-bar widget rects
(kit-owned) · settings pages beyond the boot page (per-page tap chains) · zoom/uiFontSize scaled
geometry (WIRE-LATER per hf8) · macOS traffic-light chrome · text extents under Segoe-UI substitution.

## Top-3 recommended follow-up slices
1. **Diff surface geometry band** (defects #2/#3/#8 + divider): toolbar 30→40, add the 30px divider
   column the model already computes, and rule on 17→22 line height (or declare compact density as
   D-83) — one coherent W6-forensics re-run bundle.
2. **Compact tab band + row pads** (#9 + #4 + #5): git/commit tabs 30/24→28/22, log `.pl(8)`,
   status item wrappers — pure layout constants, one suite pass over r2/r4s dumps + W9 regression.
3. **Card chrome unification** (#10 + balloon body 13px #12): one theme-level constant swap radius
   popup(8)→popup-large(10) across dialog/balloon hosts + re-capture hf6 evidence set; bundle with
   the W14 chrome pass that already owns compact metrics.
