# HANDOFF-h20 · menu armed coverage completion (.item popup tail)

Repo `E:\AIProjects\gitrune` @ rune-v5 HEAD 7dfa170 (clean) · baseline **561 lib tests**.
Rules: no git writes · python-utf8/node edits ONLY (hf19 incident law) · cargo -j 2 +
CARGO_TARGET_DIR=E:\rust-target (apps\desktop) · rustfmt temp copies ONLY · own PIDs only
(user window pid 13192 NEVER) · %TEMP%\v5h20 + before.exe snapshot FIRST.

## Snapshot (FIRST ACTION — done)
before.exe = E:\rust-target\debug\gitrune-desktop.exe copy, mtime **2026-12-30 23:03:22**
(canonical hf19 build) 141,527,040 B · sha256
`A69F050E9A8885CB47B23BA315DB14A68C29BAB921BECEB10BFC5CCBD7137370` -> before.exe.sha256.txt

## STATUS LINE (turn 2 end)
Census DONE (9 live sites + 2 declared). Helper design locked: menu.rs `ArmEntry` +
`arm_menu_keyed` (positions == chain, keyed separators preserved, folds through the EXISTING
`arm_entries_vec` — single armed core, zero duplication; `arm_menu` delegates). Next: menu.rs
edit -> app.rs 7 sites -> conflict.rs 2 sites -> tests_h20 (2, welcome-gear real Runtime) ->
gates -> live spot -> docadd.

## Census at 7dfa170 (re-located; hf19 line numbers shifted +20)
| site | key/host | why un-armed | chosen mechanism |
|---|---|---|---|
| app.rs:4911 welcome gear | "welcome-gear-menu" | 5x .item + 2x separator_keyed chain; pin present, no per-row armed lane | Vec<ArmEntry> + arm_menu_keyed (SepKey preserves gear-menu-sep-N) |
| app.rs:5169 recent project menu | "recent-menu-{row}" | 6x .item (incl. submenu parent + aria-disabled row) + 2 keyed seps + conditional .open(true) | Vec<ArmEntry> + arm_menu_keyed; submenu child vec passes un-armed (declared gap, hf19 parity) |
| app.rs:5288 recent group menu | "recent-group-menu-{row}" | 3x .item + 1 unnamed .separator() | Vec<ArmEntry> (Sep keeps default sep{index} key) |
| app.rs:7820 vcs fallback | "vcs-fallback-menu" | 3x .item | Vec<ArmEntry> |
| app.rs:12658 diff gear | "{prefix}-gear" | conditional/loop .item chain, aria-disabled rows, 3 unnamed seps | Vec<ArmEntry>; prefix host string via format! |
| app.rs:12719 diff ignore popup | "{prefix}-ignore-menu" | for-loop .item | collect ArmEntry::Row |
| app.rs:12738 diff highlight popup | "{prefix}-highlight-menu" | for-loop .item | collect ArmEntry::Row |
| conflict.rs:2676 merge compare | "merge-compare-menu" | for-loop .item x6 | Vec<ArmEntry> |
| conflict.rs:2695 merge settings | "merge-settings-menu" | 1x .item | Vec<ArmEntry> |

NOT touched (declared): app.rs:10836 "Nothing here" (nav-empty, aria-disabled placeholder — its
surface ALREADY flows arm_menu @10838; disabled rows never hover = matches ref non-selectable);
app.rs:7996 branches-popup (Custom-only panel, hf19 EXEMPT); github.rs/dialogs.rs zero Menu::new
sites (grep 0/0); menubar top-level (kit lane, shell builds no Menubar — hf19 gap stands).

## Kit facts driving the design (fe9b5cf, verified this session)
- MenuEntry pub enum Item(Box)/Separator/Label/Custom (mod.rs:66-73) — Separator constructible.
- separator_keyed records (entries.len(), key) (mod.rs:187-194) => chain position of EVERY entry
  (incl. separators) is fixed; the conversion preserves the EXACT same entry sequence so default
  keys `sep{index}` and keyed entries stay byte-identical.
- MenuItem has NO Clone; arm_entries_vec consumes Box'd Items (re-wraps via MenuEntry::item) —
  ArmEntry carries MenuItem by value, numbered positions match the original chain.
- Menu::toggle is a SINGLE Option slot (mod.rs:205/290) — the helper must NOT add on_toggle_tx
  (it would clobber the sites' own on_toggle row assignment). Host-key isolation covers the
  recent/group family instead (proven live + unit).

## Implementation log
- menu.rs: `ArmEntry` (Row / Sep / SepKey(String)) + `arm_menu_keyed` added after
  `arm_entries_vec`; the armed lane CALLS arm_entries_vec (no duplication), sep_keys snapshot
  read before consumption, fold preserves positions incl. keyed seps.
- app.rs via node (edit_app.js, anchors asserted): welcome gear (~4911), recent menu (~5169),
  group menu (~5288), vcs-fallback (~7820), diff gear/ignore/highlight (12658/12719/12738) —
  chains transcribed IN ORDER; .open(true) kept post-helper; 7 sites.
- conflict.rs via node (edit_conflict.js): compare_menu 6-row loop + settings_menu 1-row.
- tests_h20 appended (node edit_tests.js, EOF-brace proof): 2 real-Runtime welcome-route tests
  (h20_welcome_gear_item_rows_arm_selection_blue, h20_recent_menu_armed_position_follows_the_
  pointer). First run: gear green; recent RED armed.1=5 vs my wrong 4 (I forgot Copy Path at
  pos 3) — the failure itself validated position-preservation; fixed expectation to 5.
- fmt parity: repo NOT rustfmt-canonical at HEAD (byte-safe temp-copy method: app.rs 352 drift
  lines, 42 = the hf19 pin one-liners). WT re-measured: app.rs 352 (= HEAD baseline, zero new
  drift), menu.rs 17 (=), conflict.rs 21 (< HEAD 27). My blocks: pin-style one-liners kept
  (established convention), everything else rustfmt-stable; zero >120 hard violations.

## Gates (final)
- cargo test --lib -j 2: **563 passed / 0 failed** (561+2, 49.88s) -> test-final.log
  (test-run1.log 563/0 first pass, test-run2.log after fmt fixes). h19/h16/h17b/h18 suites
  unchanged = identity.
- cargo check --all-targets: **0 error / 0 warning**, exit 0 -> check-all.log.
- rustfmt: temp copies ONLY (config = repo rustfmt.toml max_width 120; --check exit 1 on HEAD
  proves the baseline drift above).
- cargo build debug: gitrune-desktop.exe 141,549,056 B mtime **2026-12-31 00:24:35** -> build.log.
- live spot (welcome route, light, before.exe vs new, own PIDs x5, pid 13192 ALIVE untouched):
  **10 checks / 0 FAIL** -> live/results.json (+ *.tree.json/*.png/runs.json). Values: gear
  pos-3 armed #d0dffe new vs #00000000 old (bug proof); PNG pixel #c9d8f6 == pin + 8/255 hover
  veil (hf19 tc identity); 4 sibling gear rows bare (single-arm); leave -> bare; keyed seps
  mounted; recent reveal pos-2 armed #d0dffe vs old bare; move pos-5 bare; recent-menu-0-sep-1
  mounted. NOTE: first oracle run misfailed 6 (BARE constant + text-pixel sampling — my script
  bugs, observed values always spec-correct; fixed, re-ran 10/0 — same lesson shape as hf19).

## Residual gaps (declared in docadd)
- submenu child surfaces (recent Move-to-Group etc.): child Vec rides `.submenu_entries` into
  kit-internal open_submenu rendering — top-level parent rows armed, children not (hf19 parity).
- keyboard roving index: kit-internal (pointer-only arming, unchanged gap).
- kit menubar top-level lane: shell builds no Menubar (unchanged gap).
- branches-popup Custom panel + nav-empty disabled placeholder: exempt-by-spec rows.

## Files for lead commit
apps/desktop/src/app.rs (+331/-161), apps/desktop/src/conflict.rs (+35/-13),
apps/desktop/src/menu.rs (+54/-0) · diffstat total 420+/174- · git status = ONLY these 3
modified files, ZERO untracked (evidence stays in %TEMP%\v5h20\, like hf19 — the lead copies
HANDOFF + docadd into docs/v5-evidence/hf20-item-arm/ at commit time).

## STATUS LINE (turn 8, FINAL)
ALL STEPS DONE: snapshot/census/helper/9 sites/2 tests/4 gates/live/docadd. 563/0 · 0e/0w ·
rustfmt drift == HEAD baseline (352/17/21) · exe 00:24:35 · live 10/0 (own PIDs, 13192 never
touched). Ready for lead commit + architect reverify.
