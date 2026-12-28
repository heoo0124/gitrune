# HANDOFF · Hotfix-3a (rune-v5, HEAD 7c75bf5) — hf3a2 finisher
LIVE FILE. Last update: turn 2, 21:10 (+08:00).

## Provenance
- Previous worker stalled ~40min mid-task; tree arrived dirty (app.rs +337/-15,
  model.rs +129/0, theme.rs +4/0) and NON-COMPILING (3 errors).
- Finisher audited the landed work, fixed the fallout, closed the wiring gaps,
  added the planned unit tests, and is running the evidence matrix.

## Audit verdict (Step 0)
Task A code MOSTLY landed but:
1. DID NOT COMPILE:
   - model.rs `StripeSizes` derived `Eq` on f32 fields -> removed Eq, added serde::Serialize (json! needs it).
   - app.rs `El::child(Option<El>)` -> `children(...)` (rune fe9b5cf has no child-Option).
   - (third error was the Serialize cascade of #1.)
2. DEAD WIRING (A2/A4 not live):
   - `stripe_context_menu` had ZERO call sites -> now called in workbench() overlay lane, gated on `s.stripe_menu.is_open()`.
   - `sync_stripe_settings` had ZERO call sites -> now called at the end of settings::apply_runtime_settings (A4 lane, ToolWindows.tsx:1108-1114 parity).
3. Warning fallout: `stripe_handle(s,...)` unused param -> `_s`; `.clone()` on `&'static str` no-ops removed.
Task B landed, and a real DESIGN GAP was found + fixed:
   - gap-left/gap-bottom/gap-right only mount while the side is visible -> after a collapse the
     handle itself unmounted, so the second double-click (restore) was UNREACHABLE live.
     Fix: `ToolWindowStore::collapsed_side(anchor)` + frame gates mount the handle alone while
     collapsed; `show()` clears a stale side stash (explicit show retires the stash so a later
     dbl-click can't re-stuff the old pair on top).

## Verified-correct landed semantics (reference ToolWindows.tsx:193-274)
- resolve(): px<44 -> icons-only with named width KEPT; >=44 -> named, width=px; floor=30 icons, cap 96.
- Left grows dragging right (`sign=+1`), right mirrored — matches rune `Drag.dx` (travel since press, total).
- Up commits `appearance.showToolWindowNames` through set_setting only if it changed; width persists to layout json `stripes`.

## Gates
- cargo check --all-targets -j 2 : exit 0, 0 errors / 0 warnings (check4.log/check5.log).
- cargo test --lib -j 2 : 456 passed / 0 failed = 450 baseline + 6 new (test1.log/test2.log):
  hf3a_stripe_width_clamps_to_44_96_band, hf3a_stripe_default_mode_rects_unchanged_no_labels,
  hf3a_stripe_named_mode_renders_labels_and_width, hf3a_show_names_toggle_roundtrip_and_persist,
  hf3a_stripe_drag_overrides_its_own_side_only, hf3a_gap_double_click_collapses_and_restores_size.
- exe: E:\rust-target\debug\gitrune-desktop.exe (20:50 build, includes the remount fix).
- FINAL: evidence run5 = 55/55 PASS (evidence-run5.log, results.json). DONE.

## Evidence (%TEMP%\v5h3a\hf3a.py; run1 37/51, run2 42/52, run3 in flight)
- E1 default regression: 13/13 PASS vs 7c75bf5 baseline tree (gap3/a1, exe mtime 19:14:20).
- E3 4/5->5/5 PASS: menu rows verbatim ["Hide","Move To","Show Tool Window Names"], checked state
  flips (unchecked -> tap row -> stripe 60 + settings.toml true -> row checked). Row tap works with key
  `stripe-menu-git-names` (NO rect=0 problem this rev — rows carried real rects).
- E4 all PASS: mid-drag live named + labels; drag commit writes setting + layout json stripes.left=70;
  rerun named at DEFAULT 60 with bytes keeping 70 (write-only layout lane, Hotfix-2 b2 precedent — honest NOTE);
  cross-back below floor -> live icons-only 34.
- E5 all PASS: collapse 240->gone (side unmounts, gap stays), restore ->gone->240 + visible.left back;
  bottom after git tap 280->gone->280; drag regression 240->360 + persisted.
- E2 FAIL root cause: settings row y=910 outside the 636-tall card. rune wheel dy=-420 scrolls the
  body down (PROBE: wneg moved row 910->690) -> fixed in run3.
- Harness lessons: script `double-click` step supported (2 presses gap 0.15s inside the interval,
  rune tests/integration/script_double_click.rs); post-collapse geometry shifts the handle left, so
  the restore leg uses key-based double-click (`gap-left`/`gap-bottom`).

## Files for lead commit
- apps/desktop/src/app.rs   (Task A fields/stripe/handle/menu/button + Task B dbl-click/remount gates + 6 tests)
- apps/desktop/src/model.rs (StripeSizes + stripes in to_json + toggle_anchor_side + collapsed_side + show() stash retire)
- apps/desktop/src/theme.rs (+fg_stripe_label token)
- apps/desktop/src/settings.rs (apply_runtime_settings -> sync_stripe_settings)
- docs/v5-log.md            (append the Hotfix 2026-12-28-3a section)
- NO git writes (rule). Evidence dir %TEMP%\v5h3a\.

## TODO (finisher) — ALL DONE
1. run5 = 55/55 PASS (evidence-run5.log + results.json, exe_mtime Mon Dec 28 20:50:23).
2. docs/v5-log.md section appended (## Hotfix 2026-12-28-3a ... , D-76 + stripes mapping
   declarations + evidence table + process honesty + empty 架构师独立复验 line).
3. Final gates re-run after ALL edits: check-final.log exit 0 (0e/0w), test-final.log
   456/0. Final diff saved: hf3a2-final.diff (900 lines).
4. Gap rows upgraded: g02 #45 (stripe widths band 44/56/96 was dead constants -> live),
   #46 (named-mode button: label under icon, min-h 44, 11px, fg-stripe-label),
   #47 (named gap 4px), #51 (stripe context menu — was ABSENT, now E3/E3d verbatim),
   #54 (stripe resize handle — was ABSENT, now drag-toggle E4a-d), g20 #117
   (Show tool window names field — was persisted-never-read/WIRED-stub, now drives live
   re-render E2/E2b). Ledger note: %TEMP%\v5w2\coverage.md is LEDGER-LOST (docs/v5-acceptance.md:27,52);
   g20 ledger = docs/v5-acceptance.md:45 + v5-log:208 (dir no longer on disk) — row ids cite
   docs/v5-gap-data/g02-window-chrome.json / g20-settings.json items[45,46,47,51,54] / items[117].
5. Leftover process check: 1 gitrune-desktop alive = PID 12384 release exe started 19:36 —
   NOT in my recorded PIDs -> untouched per own-PIDs rule.
