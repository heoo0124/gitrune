# HANDOFF-h15 · hotfix-15 clock item + button band ruling — FINAL
Repo E:\AIProjects\gitrune @ rune-v5, base HEAD 0c8c2a9 (clean at start; still 0c8c2a9, ZERO git
writes). Discipline: cargo -j 2 + CARGO_TARGET_DIR=E:\rust-target from apps\desktop; python-utf8
edits only (no PowerShell text replace); %TEMP%\v5h15 created first; own-PID taskkill only
(user window pid 18760 NEVER touched; live run pid 22736 self-killed).

## Item ledger
| # | Item | Decision | Landed |
|---|---|---|---|
| 1 | AUDIT row 5 — status clock right inset 10 vs spec 14 (bar pad-right 10 + `.item` pad 4, StatusBar.module.css:8/:24-29) | Clock text wrapped in an `.item` box reusing the PREVIOUSLY-DECLARED-UNUSED `statusw::ITEM_PAD_X=4.0` (app.rs:10288-10301, 1 line → 13). D-1 untouched (clock stays, chrome only). Inner label keyed `status-clock-text` | unit: `tests_h15::h15_status_clock_item_pad_right_is_14` + `h15_clock_item_pad_survives_compact` (real Runtime, laid-out rects); LIVE: shop-h7 --tree dump — bar [0,866,1440,34], item [1391.15,873,38.85,20], lbl [1395.15,873,30.85,20] → inset **14.0 exact** (was 10.0); results.json **9 checks / 0 FAIL** |
| 2 | pr/gate button band 24 vs --h-button 28 (audit known-deviation; brief number "#7") | INVESTIGATE ONLY → **button-ruling.md** (options A/B/C, blast-radius table, 128 render-side kit Button census cfg(test)-aware, kit table cites metrics.rs:79/actions.rs:350-355, metrics.button hook unused). **Recommendation B** (per-component lanes: dialogs→kit Large 28 via helper, toolbars keep Regular 24). NO kit edits | paper delivered; implementation deferred to lead (staged B1/B2/B3) |
| 3 | remaining trivial minors | audit.json's 4 minor rows ALL closed at hf14 (#9/#10/#12/#13); no open 1-constant+cite rows left → deferred list in docadd (button band impl, item text line-box 18.2 family, popup-radius unification W14 bundle, badge pill kit-limit, stripe compact declared) | no code |

## Repins
ZERO repins (no existing test encoded the clock inset). 533 = 531 + 2 h15; no deletions.
settings.rs cfg(test) census trap documented (attribute gates a fn, not the module) — corrected
in the ruling paper.

## Gates
- cargo test --lib -j 2: **533 passed / 0 failed** (cargo-test-lib-final.txt; run mid-wave was
  532+1-red = my own inverted right-pad assert, fixed in-test; final green)
- cargo check --all-targets: **0 error / 0 warning** (cargo-check-final.txt, Finished 15.93s)
- cargo build debug: mtime **2026-12-30 06:41:39**, 141,466,112 B (build-debug.txt)
- rustfmt: HEAD app.rs 22 regions ↔ CUR 22 regions, +12-shift exact 1:1 → **zero NEW hunks**
  (fmt-baseline-proof.txt, fmt_audit4.py; repo rustfmt.toml via --config-path)
- live dump: h15.py, 1440×900, own recents dir, GITRUNE_VERSION=0c8c2a9+h15-clock, 0 FAIL
- regression h14 band probes: N/A — change is confined to the workbench_status clock child; no h14
  probe reads status item rects; the h14/ma/hf13 unit bands all rerun green inside the 533.

## Files for lead commit
apps/desktop/src/app.rs (+80/−1: clock wrapper + tests_h15) ONLY.
Evidence mirror for docs/v5-evidence/hf15-clock-ruling/: everything under %TEMP%\v5h15\.
Docs section: %TEMP%\v5h15\docadd.txt (ends with empty `- 架构师独立复验：` line).
