# HANDOFF-H5 — tool-window ⋮ "Resize ▸" submenu (D-82 beyond-reference)

Branch rune-v5 HEAD 44d316e. Worker hf5-resize. Living file — update EVERY step.

## Status log
- [x] Verified pieces (facts in final report): W12 lane resize_toolwindow (app.rs:4042 now) step 40,
      clamp 80..4000 + anchor floor; ⋮ builder tw_corner_actions :9010; MOVE_TARGETS order; kit API.
- [x] FOUND + FIXED bug: W12 chord wrote only s.tw.sizes; save_tw_layout clobbers store from LIVE
      tw_left/right/bottom -> chord invisible + unpersisted. Lane now writes live field (sanitize
      + anchor MIN floor like gap drag / hf4 read-back) + store + save. W12 test teeth extended.
- [x] Implemented: RESIZE_ROWS table + tw_resize_row_keys (app.rs ~4010); ⋮ Resize submenu between
      Move To and Maximize with 4 rows keys tw-{id}-opt-resize-{left,right,up,down}, labels verbatim,
      shortcut hint from model::shortcut_label (the chord text), on_select = resize_toolwindow(dir).
- [x] Tests: +3 (hf5_corner_menu_orders_resize_between_move_and_maximize [REAL Runtime options_probe,
      y-order of 4 rows + labels + route table pins], hf5_resize_rows_move_live_size_persist_and_match_the_chords,
      hf5_resize_repeated_rows_clamp_at_min_and_max [floor = anchor MIN_*: bottom stops at 90]).
- [x] cargo test --lib -j 2 = 484 passed / 0 failed (481 baseline + 3). check --all-targets clean.
- [x] exe rebuilt 01:36:02 (fresh). run1 = 29/32 (fails: E4 physical chord not fired = reference
      shares the strokes, W14 focus gap — see below; E3/E6 floor 80 vs read-back 90).
- [x] run3 = 33/33 PASS (0 FAIL). reg3a (hf3a reuse, E4c stale pre-hf4 expectation updated to the
      hf4-restored 74 with comment) = 55/55; reg4 (hf4 reuse) = 35/35 vs final tree.
- [x] fmt: my hunks clean. clippy: my lines 0 new warnings (4083/9103/9104 = pre-existing HEAD,
      untouched: dispatch collapsible-if + Move To *slot auto-deref). hf5 builder loop de-ref'd.
- [x] docs/v5-log.md: Hotfix 2026-12-28-5 section appended (D-82 declaration, evidence table,
      NOTE about shared strokes/W14, lead-verify bullets, trailing empty `- 架构师独立复验：`).
- [x] U+FFFD scan app.rs + v5-log.md = 0; user PIDs 12384/12428/24384 alive at end; my 13 PIDs exit.
- [x] FINAL TREE COMPLETE: clippy polish (builder de-ref) rebuilt exe 01:58:51; run5=33/33,
      reg3a run3=55/55, reg4 run2=35/35, cargo test --lib=484/484, check --all-targets 0/0,
      fmt clean in scope (existing HEAD debt untouched), U+FFFD=0, user PIDs alive, mine exited.
      git diff: apps/desktop/src/app.rs +179/-5, docs/v5-log.md +31/-0. NO git writes. DONE.

## Chord-lane fact table (for lead audit)
resize_toolwindow(dir) — step 40px, clamp 80..4000 then anchor floor (140/160/90):
| dir (chord=menu row) | side written | effect |
| left  = Resize Left  (Ctrl+Alt+Shift+Left)  | tw_left   +40 | left side widens |
| right = Resize Right (Ctrl+Alt+Shift+Right) | tw_right  +40 | right side widens |
| top   = Resize Up    (Ctrl+Alt+Shift+Up)    | tw_bottom +40 | bottom grows taller |
| bottom= Resize Down  (Ctrl+Alt+Shift+Down)  | tw_bottom -40 | bottom shrinks |
Reference differs: resizeDelta(store.ts:524) grows the FOCUSED window's INNER edge by 24
(left-window "left" arrow SHRINKS); shell has no tw focus model (W14) -> W12 side-stretch kept,
rows = chords verbatim (D-82 declares both facts).

## Discipline check
PIDs: own only (taskkill /PID; 12384/12428/24384 verified ALIVE at end of run1, never touched).
No git writes to repo (read-only status/diff). Edits via edit tool only. CARGO_TARGET_DIR=E:\rust-target.

## Files for lead commit
- apps/desktop/src/app.rs (lane fix + RESIZE_ROWS + submenu insert + 3 tests + W12 test teeth)
- docs/v5-log.md (append section)
Evidence: %TEMP%\v5h5\ (hf5.py, run1/run2.log, results.json, e*.tree/png/script/rec-*, hf3a_reuse.py,
reg3a/, baseline-test.log, test1.log, check1.log, build1.log, HANDOFF-h5.md) + before/after table below.

## Before/after
| surface | before (44d316e) | after |
| ⋮ menu rows | Move To / Maximize / Hide | Move To / **Resize** / Maximize / Hide |
| Resize submenu | none | Resize Left/Right/Up/Down (4 rows, enabled, chord hints) |
| chord effect | store-only, invisible, clobbered on next save | live side moves +40, persists, restores |
