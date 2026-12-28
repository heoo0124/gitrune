# HANDOFF · hotfix-4 (UX) — tool-window layout read-back on project open
Repo E:\AIProjects\gitrune · branch rune-v5 · HEAD 4593f54 (NO git writes ever)
CARGO_TARGET_DIR=E:\rust-target · cargo -j 2 · runs from apps\desktop
Edits ONLY via edit / write / node / python-utf8 (shell text-replace BANNED for UTF-8 sources)
Demo copy: %TEMP%\v5demo\shop-h4 (clone-no-hardlinks of %TEMP%\v5demo\shop; robocopy /COPY:DAT so .git is copied, NOT hardlinked). User windows 12384/24384 exist — NEVER /IM kill; Popen + taskkill OWN PIDs only.

## STATUS (update every turn)
- [x] Step-0 audit complete (cites captured below).
- [x] Baseline: cargo test --lib -j 2 => **474 passed / 0 failed** (baseline-test.log)
- [x] model.rs `ToolWindowStore::from_json` read-back (visible/sizes/splits/stripeButtons/stripes/maximized/collapsed/collapsedSizes) + `Anchor::from_key` + `toolwindows::SLOTS` + to_json adds collapsed/collapsedSizes + PartialEq.
- [x] app.rs `load_tw_layout` (read+apply to tw_left/right/bottom+store, defaults on ANY failure) wired into `open_project` (only on SUCCESS, after refresh sets root_path).
- [x] **Pre-existing hole fixed**: the `layout.restoreDefault` ACTION (app.rs:4239) reset the store but not the LIVE tw_* widths (menu-row lane always did). With read-back live that re-persisted/returned the old width -> action now resets tw_* too (guarded by w12_layout_restore test).
- [x] +7 unit tests (3 model, 4 app). cargo test --lib -j 2 => **481 passed / 0 failed** (test3.log).
- [x] fmt clean on my lines; clippy clean on my lines (2 deny errors app.rs:10570 + diff.rs:464 = PRE-EXISTING at HEAD, out of scope).
- [x] debug exe fresh build 00:17:48 (build1.log EXIT=0).
- [x] live demo %TEMP%\v5h4\hf4.py: **run2 = 35 checks 0 FAIL** (run1 22/30 -> 8 fails were all evidence-SCRIPT aiming bugs after the read-back shifted gap x + a restore-lane gap; zero product fails). results.json + 18 .tree.json + 18 .png, every run rc=0.
- [x] docs/v5-log.md append Hotfix 2026-12-28-4 (edit tool only, UTF-8 verified no U+FFFD).
- [x] FINAL REPORT to lead: reference-cite list, diff, cargo tails, evidence table, upgraded-PART register, files-for-commit.
- diff: app.rs +239/-3 (6 hunks) | model.rs +267/-1 (5 hunks) | v5-log.md +29. Saved to %TEMP%\v5h4\hf4.diff.
- ALL DONE. Working tree = exactly 3 modified files (git status clean otherwise). 0 git writes.


## Before-fix column provenance
- hotfix-2 b2 (v5-log:247, lead-approved): fresh process CANNOT show 360 (write-only lane).
- hotfix-3a E4c (v5-log:272): fresh process named but reverts to DEFAULT 60.
- This rev run B: restored 360 (E1b) + named 70 (E2b) + collapsed/handle x=40 (E3b) = the delta.


## Reference cites (file:line, verified)
- src/workbench/toolwindows/store.ts:48 STORAGE_PREFIX "openidea.layout.v1:" ; :201-203 storageKey=prefix+scope(root)
- :205-213 readStorage: localStorage.getItem + JSON.parse in try/catch -> null on any failure
- :215-235 persist(): writes {v:2, visible, sizes, splits, placements, stripeButtons}; visible = distractionFreeStash ?? current (:226)
- :237-246 sanitizeSizes: finite 80..4000 rounded, else keep DEFAULT_SIZES (:31 left240/right300/bottom280)
- :251-260 sanitizeSplits: 0.1..0.9 else DEFAULT_SPLIT
- :291-296 sanitizeStripeButtons: boolean entries only
- :298-306 sanitizeVisible: six slots string-or-null; absent -> DEFAULT_VISIBLE {left:"project"} (:47)
- :329-347 loadToolWindowLayout(scope): setState({...initial(), scope, visible, sizes, splits, placements, stripeButtons, mounted})
- src/workbench/activate.ts:43-48: onProject(root) synchronously loadToolWindowLayout(root) on every root switch (the mount-restores cite)
- ToolWindows.tsx:147-172 stripes (openidea.stripes.v1) readStripes clamp 44..96; :1088 names = setting showToolWindowNames (default OFF); :1106 stripes[side].names ?? appearance.names

## Shell cites (file:line, verified)
- app.rs:3529 tw_layout_path (per-root flatten, config_dir/layout.<key>.json) — was write-only
- app.rs save_tw_layout (~3540) copies tw_left/right/bottom into sizes on every change
- model.rs:1120 ToolWindowStore fields; :1354 to_json (hf3a added stripes; hf4 adds collapsed/collapsedSizes)
- model.rs:1284 toggle_anchor_side (hf3a collapse stash semantics)
- app.rs:8471 stripe_width reads tw.stripes; :8455 stripe_names_on reads the SETTINGS key (mode source = settings, hf3a split preserved)
- app.rs:8295 frame_islands gated by collapsed_side() (hf3a gate interplay — restore must keep handle mounted)
- app.rs:13600/13820 tests read layout file (pattern for hf4 asserts)
- app.rs:8595/8993/4239 "Restore Default Layout" action (W12 test w12_layout_restore...) — MENU action, distinct from startup read-back; do not confuse

## Declared gaps (honest)
- placements NOT restored — shell "Move To" rewrites visible in place (app.rs move_tool_window), no placement table exists. Reference stores placements but the shell's model never did.
- hideAll / Distraction-Free stash session-only — reference persists distractionFreeStash in place of visible (:226); our hideAll stash is not on the restart surface (matches reference NOT saving transient DFM).
- focused / lastActive / mounted runtime-only in the reference too (store.ts:83-86).
- Multi-root N/A (single-root shell).

## Evidence plan (%TEMP%\v5h4\)
- run A: open shop-h4 → gap-left drag +120 (240→360) → dbl-click collapse? no — set named via stripe drag 70 → dbl-click gap-left collapse → close; layout json bytes captured.
- run B: FRESH process, SAME recents dir → dump: toolwindow-project width 360 (before-fix 240); stripe 70; collapsed STILL collapsed, gap-left handle mounted x=40; dbl-click → restores 360.
- corrupt: write garbage layout json → opens at defaults, rc=0 no crash → next save rewrites clean.
- Restore Default Layout action lane → persists defaults.
- regressions: E5a gap rect length ≥700; dbl-click memory now FROM STORE.
