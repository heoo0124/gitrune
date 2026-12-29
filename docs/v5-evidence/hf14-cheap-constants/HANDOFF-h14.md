# HANDOFF-h14 · hotfix-14 cheap-constants wave — FINAL
Repo E:\AIProjects\gitrune @ rune-v5, base HEAD 088d395 (clean; still 088d395, ZERO git writes).
Discipline: cargo -j 2 + CARGO_TARGET_DIR=E:\rust-target from apps\desktop; edit-tool only;
%TEMP%\v5h14 created first; own-PID taskkill only (user window 24536 NEVER touched); baseline
**524 lib tests green** captured first (cargo-test-baseline.txt).

## Item ledger (each: AUDIT.md/audit.json oracle cite → decision → pin)
| # | Defect (oracle) | Decision | Landed |
|---|---|---|---|
| 4 | log rows left padding 8 vs 0 (AUDIT row 4, GitLog.module.css:176-189 `.row padding 0 8px`) | `.pl(8.0)` on the WHOLE row (logview.rs:542-552) — CSS box model: the graph <svg> is a row FLEX child (GitLog.tsx:2098-2102), padding-box contains it → reference shifts graph too; lane math x=7+14·lane is CELL-relative (GitLog.tsx:2198; log.rs:1245 lane_x_of) so it stays valid, paint x rides +8 uniformly | h14_log_rows_pad_left_8 (rect chain graph@+8, gaps 8/8/8, col widths 130/120, pitch 26); live before 0.0 → after **8.0** |
| 9 | tab band 30/24 vs strip 28 + tab 22 (AUDIT row 9, Tabs.module.css:15/:34-36 variant="compact", GitLog.tsx:173, CommitView.tsx:143) | 4 constants → `theme::h_tab()` (=css_px --h-tab 28, tokens.css:261) for commit_tabs+git_tabs bars, tab pill 24→**22.0** both bars (calc(28−6), the min-height:22 floor); items_center keeps labels/badges centred, neighbours (content below) gain 2px, tiling verified | h14_compact_tab_band_is_28_and_22 (+pill inset 3.0, label inset 5.0 centring); live before 30/24 → after **28/22** |
| 10 | dialog card radius 8 vs --radius-dialog 10 (AUDIT row 10, Dialog.module.css:29-31 window variant, Dialog.tsx:231; toast row --radius-popup-large 10 css:127) | NEW `theme::radius_dialog()`=css_px("radius-dialog",10) + `radius_popup_large()`=10. DIALOG lane only: dialogs.rs dialog_card, app.rs unsaved/goto/new-branch/merge-picker/about, logview paths/goto/tag/rename, stash×2, worktree, conflicts, merge-confirm, settings-card, commit dialog_card, menu delete/rename/put-label/local-history, github checkout/remote-branch (literal 6.0 → dialog lane); balloons → radius_popup_large. KEEP 8: titlebar widgets (g02-14), menus (menu.rs 1354..1706 are Menu popups — the new-popup-card is a listbox popover, kept), commit-options popover (anchored popup), branch popup (logview 2393) | h14_dialog_cards_radius_10_popups_stay_8 (5 cards radius 10 via Runtime::elements + gear stays 8) + h14_balloon_toast_radius_10; live new-branch-card r=8→**10**, gear-button stays **8**, balloon r=8→**10** |
| 11 | stripe named label line-box 12 vs 13.2 (AUDIT row 11, ToolWindows.module.css:289-292 11×1.2) | **EXPRESSIBLE** — rune TextStyle carries line_height (tok.rs:98/135; theme.rs already sets ui lh 20): stripe label font → `k.ty.small.lh(13.2)` | h14_stripe_named_label_line_box_13_2 (text_style.lineHeight==13.2 + laid-out box 13.2, ±1/64pt snap); live before lh 12 → after **13.2** |
| 12 | balloon body font 11 vs --fs-ui 13 (AUDIT row 12, Feedback.module.css:171-180 .toastBody NO override + wraps + max-height 40vh) | `k.ty.ui` AND `.wrap()` — audit warned wrap tuning at 11; the BEFORE dump proved a WORSE latent defect: kit default nowrap → body was a single 266px clipped line (h=12). After: 4 real lines at lh 20, card 68→**132**, stack bottom anchor stays **854** (grows upward; ma_balloon_bottom untouched green) | h14_balloon_body_font_ui_13_wraps_more (size 13 + wrap flag + ≥2.5 lines + anchor 854 + bounded ≤40vh+60); live before 11/1line → after **13/4 lines** |
| 13 | tree icon→label 5 vs effective 6 (AUDIT row 13; tree.rs:650 doc-comment "row gap 4" contradicts ROW_GAP=5) | Spec (CSS) wins: ROW_GAP 5.0→**4.0** (matches its own doc-comment) + new `ICON_MR 2.0` applied on the icon row (menu.rs) → effective 4+2=**6** == reference; doc-comment contradiction resolved in place | h14_tree_icon_label_gap_is_6 (rect chain + resolved margin lane); live before 5.0 → after **6.0** |

## NOT done (stated)
- **#7** kit h-button 24 vs 28 global — needs kit-level review (brief skip).
- diff toolbar centring polish — hf13 landed TOOL_H 40 + inset-8 pin already; nothing left this wave.
- status clock right inset (#5) — not in this brief's item list → next wave (slice-2 partner).
- Anything requiring `crates/ide-*`/reference rebases or kit edits: none touched.

## Repins
**ZERO repins.** No existing test encoded the old values (grep pre-verified: no asserts on log row x,
tab 30/24, card radii, stripe lh 12, gap 5, body 11). One visibility widening: `tests::stripe_probe`
→ `pub(crate)` (hf3a suite untouched, reuses its lane). 531 = 524 + 7 h14, no deletions.

## Gates
- cargo test --lib -j 2: **531 passed / 0 failed** (cargo-test-lib-final.txt; run1 527+4-red→fixed expectations, final all-green)
- cargo check --all-targets: **0 error / 0 warning** (cargo-check-final.txt)
- build debug: **2026-12-30 05:56:08**, 141,465,600 B (build-debug.txt)
- rustfmt: HEAD not clean (app.rs 22 hunks baseline); this wave added **zero new** hunks (cur==orig per file, cargo-fmt-h14.txt)
- results.json: 57 rows — after+gate **0 FAIL** (before-tag rows fail BY DESIGN, they document the drift; deltas.md)
- regressions: hf13 h13.py copy **15/15** (h13-regress-results.json); journey J2 quick (archived driver, JR_EXE override, J1+J2 trimmed) **13/13** (jr/j2-results.json)
- git: working tree = 13 M files + docs/v5-evidence/hf14-cheap-constants/ (new); NO commits/stash/checkout writes

## Files for lead commit
apps/desktop/src/{app,commit,conflict,dialogs,github,logview,menu,notifview,settings,stash,theme,tree,worktree}.rs
+ docs/v5-evidence/hf14-cheap-constants/** (mirror of %TEMP%\v5h14 evidence) + docs/v5-log.md (docadd.txt section).
