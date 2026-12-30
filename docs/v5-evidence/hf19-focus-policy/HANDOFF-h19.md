# HANDOFF-h19 · state policy bundle (STATE #7 / #5 / #8, +#16)

Repo `E:\AIProjects\gitrune` @ rune-v5 HEAD 6fddd3a (clean) · baseline **555 lib tests**.
Rules honored: no git writes · cargo `-j 2` + CARGO_TARGET_DIR=E:\rust-target (apps\desktop) ·
python/node edits only · rustfmt on temp copies ONLY · own PIDs only (pid 20596 never) ·
STOP-and-report if kit API blocks.

## Snapshot (FIRST ACTION — done)
before.exe = E:\rust-target\debug\gitrune-desktop.exe copy, mtime **2026-12-30 20:14:40**
(canonical hf18 build) 141,476,864 B · sha256
`588843774A0A4D006EADFB1B6F32D0FF4F205BD99267B6DB87877071F498EE4C` → before.exe.sha256.txt

## STATUS LINE (turn 1 end)
Investigation done for all 4 items; implementation NOT started. Kit API check: NO blocker found
so far (all lanes shell-side; see item notes). Next: verify MenuEntry pub-ness + keyboard arming
probe, then implement Item 1 lane → Item 2 shared armed fn → Item 3 pressed split → Item 4.

## Kit API facts (fe9b5cf, read-only verified)
- `MenuItem::selected(bool)` item.rs:207 PUBLIC; `MenuItem::state(State)` via state_setters!
  (controls/mod.rs:7-20, item.rs:361) PUBLIC; `MenuItem::on_hover(f(&mut S, inside, tx))`
  item.rs:398 PUBLIC (fires enter/leave; render.rs:349-417 wraps user hover handlers).
- render.rs:103 `selected_fill = look.selected_fill.or(mm.selected_fill).unwrap_or(c.pressed)`
  → CONFLATION: menu armed/selected fill = `c.pressed` UNLESS overridden per-Menu via
  `Menu::selected_fill(Color)` (mod.rs:284, PUBLIC) — **so the #8 palette swap is NOT blocked**.
- render.rs:191 armed+selected → `over(hover, selected_fill)`; :195 selected-only → selected_fill;
  :199 non-selected rows get `focus_highlight(hover)` (rune-el focus.rs:502: painted while the row
  is focused by keyboard OR pointer — the kit's own roving lane, grey = c.hover).
- `Menu::entries` is PRIVATE (mod.rs:86) → no post-build rewrite; arming must attach at item-build.
- kit Button press fill = `s.pressed` = Palette.pressed (actions.rs:385/395/403, skin.rs:80/84);
  IconButton toggle-active (`pressed(true)`) fill = `look.active_fill.unwrap_or(s.pressed)`
  (icon_button.rs:206) — shell `filter_toggle` (logview.rs:388-401) rides this lane.
- `ListRow::selected` uses c.pressed (list_row.rs:347) — shell has ZERO ListRow consumers (grep).

## Item 1 — #7 unfocused-selection shades (per-panel focus-within lane)
Reference gate law: List.module.css:62 applies the inactive shade ONLY for `.list[tabindex="0"]`
(i.e. ref `List focusable` = default true, List.tsx:194); Tree.module.css:76-78 gates the tree.
REUSED pattern = logview.rs:509-526 host + row fill branch :563-571 (hf16).

### Focus-host census (lane decision per cite)
| site | shell | ref lane | gate? |
|---|---|---|---|
| project tree rows | menu.rs:287-311 host `project-tree` (tab_index+focusable), fill :372-378 | Tree.module.css:72-78 focus-within gate | **GATE** |
| log commit rows | logview.rs:509/:563 | GitLog.module.css:242-248 | done hf16 |
| settings sidebar rows | settings.rs:3597-3633, fill :3617 | SettingsDialog.module.css:40-50 "selection stays blue … NOT focused" | **EXEMPT (spec says always-active; brief item corrected by cite)** |
| branches popup rows ×4 | app.rs:8032/8071/8103/8206 | BranchWidget.tsx:472/722 `focusable={false}` → tabindex −1 → gate :62 cannot apply | **EXEMPT** (report to lead — brief listed it) |
| new-popup rows | menu.rs:1295-1323 | NewPopup.tsx:80 `focusable={false}` | **EXEMPT** |
| dialog select_list rows | dialogs.rs:948-982 (`{key}-opt-…`) | inputDialogs `<List>` default focusable → gate YES | **GATE** |
| dialog remotes rows | dialogs.rs:1267-1297 | same family | **GATE** (same flag) |
| stash panel rows | stash.rs:808-849 (`stash-row-N`) | CommitView.tsx:1204 `<List>` no focusable=false → gate YES | **GATE** |
| commit change-list rows | commit.rs:1982-2010 (`commit-row-N`) | verify vs ref changes list lane | VERIFY |
| log branch/file rows | logview.rs:189-201/:956-968 | verify vs ref (GitLog side panels) | VERIFY |
| PR rows | github.rs:3533 | github/list/List.module.css: NO selection gate at all; STATE.md:96 measured EXACT | EXEMPT |
| welcome recent rows | app.rs:5238/5336 mix lane | Welcome.module.css:168 exact per STATE.md:87 | EXEMPT |

Mechanism: per-host bool on App (`tree_focus_within`, `stash_focus_within`, `dialog_list_focus`,
…), host `.focusable(true).tab_index(0) .on_focus_within_change(...)`, row `.on_press` also
`tx.focus(host, false)` (hf16 dead-line lesson: rows aren't focusable), row fill =
`if focus_within { t.bg_tree_selected } else { t.bg_tree_selected_inactive }`.
Values: bg_selected == bg_tree_selected both base themes; bg_tree_selected_inactive #33353b/#e9eaee.
Tests: 2–3 real-Runtime (tree inactive→active flip on focus; stash or dialogs arm).

## Item 2 — #5 menu pointer-armed rows → selection blue
Mechanism (no kit edit): shell App holds `menu_armed: Option<(Rc<str> menu_host, usize idx)>`;
ONE shared entry-rewriter helper (menu.rs) that takes `Vec<MenuEntry>` + host key + &App and for
each Item entry sets `.selected(armed==i)` + `.on_hover` writing/clearing `menu_armed`
(rebuild-on-hover is the standard shell reactive lane; menu surface rebuild is cheap).
Menu selected_fill pinned spec-exact via `.selected_fill(t.bg_tree_selected)` per menu in the
same helper (decouples from #8 palette). Gaps (declare): keyboard-armed rows ride the kit's
`focus_highlight` grey (runtime-internal roving; shell sees no index — probe first), disabled/
aria-disabled rows never fire on_hover (matches ref non-selectable), `Menu::custom` rows skipped.
Covers: context menus + popups that flow entries through the helper; menubar built elsewhere =
census honestly.

## Item 3 — #8 press lane split (option (a) = available)
Resolution: theme.rs:715 `pressed: t.bg_selected` → `pressed: t.bg_toolbar_pressed`
(#ffffff29 dark / #00000020 light = spec Button.module.css:69/:95, BarButton:18; token parsed
hf14, currently zero paint consumers). Consequences + compensation:
- kit Button press → translucent (spec) ✓
- menu armed/selected → would drop to translucent: FIXED by Item 2's `Menu::selected_fill(bg_tree_selected)`
- IconButton toggle-active (filter_toggle) → would drop: compensate `.active_fill(t.bg_toolbar_selected)`
  if the setter exists (icon_button.rs:206 reads look.active_fill — VERIFY public setter);
  spec Button.module.css:101-102 aria-pressed = --bg-toolbar-selected (#2e4d89) — reprice vs old
  bg_selected #2a4371 (Δ small, spec-correct); pin with regression test.
- slider/date-picker/segmented/number-pad: shell uses none (census via grep — verify).
- ListRow: zero consumers.
Report = option (a) fully shell-side, no kit conflation left unresolved.

## Item 4 — #16 stripe active+hover (1-liner)
app.rs stripe button (~:9062-9105): suppress the hover overlay while open/pressed:
`.hover(if pressed { TRANSPARENT } else { t.bg_toolbar_hover })` — ref ToolWindows.module.css:
271-274 `.stripeActive:hover` = selected bg ONLY; stripe-hover ≡ toolbar-hover value
(STATE.md:90) so suppression == exact lane.

## Gates plan
cargo test --lib -j 2 (555+N/0 raw tail) · check --all-targets 0e/0w · rustfmt temp-copy parity ·
build debug mtime · live A/B vs before.exe ≥12 checks own PIDs · rerun h16 la..lg + h17b identity
suites (fills repriced? lanes expected unchanged — verify).

## Implementation log (hf19b)

- 21:58 marker appended; baseline `cargo test --lib` dispatched in background (-j 2,
  CARGO_TARGET_DIR=E:\rust-target) → %TEMP%\v5h19\baseline-test.log. Tree clean at 6fddd3a
  confirmed (git status 0 lines); before.exe sha verified vs file.
- Kit preflight RESOLVED (no blocker): `Kit.metrics` is PUB (tokens/kit.rs:555) and
  `IconButtonLook` is re-exported (kit lib.rs:387 → tokens/metrics.rs:14) — the item-3
  compensation rides `k.metrics.icon_button_look = Some(IconButtonLook { active_fill:
  Some(t.bg_toolbar_selected), ..Default::default() })` (public field path, no kit edit).
  `MenuItem::on_hover` PUSHES to self.hovers (item.rs:398-404) → no clobber risk.
  `over()` pub (lib.rs:526) for armed==selected highlight pin. Menu close ALWAYS closes the
  bound MenuState (compose_dismiss, state.rs) → per-item on_select close is belt-and-braces
  (existing behavior, untouched).
- Edit order: Item 4 (1-liner) → Item 3 (theme pressed split + look + repins) → Item 1
  (GATE hosts focus-within lanes) → Item 2 (menu_armed shared rewriter) → tests_h19 → gates.
- VERIFY decisions from ref reads: commit change-list GATE (ref Tree.tsx:638 tabIndex=0 +
  Tree.module.css:76-78) · log branches GATE (same `<Tree>` family, GitLog.tsx:545) ·
  log files GATE (GitLog.tsx:2681 `<Tree>`; .fileRow is chrome-only, selection rides the ref
  Tree row class → same lane) · dialogs/stash GATE via List.module.css:62 (hosts already
  focusable+tabindex 0). EXEMPT corrections to cite in docadd: settings (SettingsDialog
  .module.css:40-50), branches popup ×4 + new-popup (focusable={false} → tabindex −1), PR
  (github/list/List.module.css no gate), welcome; plus new EXEMPT: menubar top-level
  (menubar.rs its own lane — gap-declares if unreachable).
- Keyboard-roving armed index: kit roving focus + focus_highlight are runtime-internal
  (menu render applies `focus_highlight(hover)`; no public focused-index on MenuState
  (phase/open_submenu only, state.rs:56-60)) → declared GAP per HANDOFF (armed = pointer
  only).

### Step log
- 22:05 baseline gate: `cargo test --lib` **555 passed; 0 failed** (21.76s) →
  %TEMP%\v5h19\baseline-test.log (exit 1 from Out-File pipe quirk only; tail OK).
- 22:06 Item 4 LANDED: app.rs stripe_button `.hover(if pressed { TRANSPARENT } else {
  bg_toolbar_hover })` + cite comment (ToolWindows.module.css:271-274).
- 22:08 Item 3 LANDED (theme side): theme.rs palette `pressed: t.bg_toolbar_pressed`
  (+censused: shell's ONLY `.pressed(` consumer is logview filter_toggle:395 — grep proves
  one hit; zero Slider/Segmented/DatePicker/NumberPad consumers; ListRow zero per HANDOFF)
  + `kit.metrics.icon_button_look = Some(IconButtonLook { active_fill:
  Some(t.bg_toolbar_selected), .. })` compensation (public field, tokens/kit.rs metrics pub;
  IconButtonLook re-exported kit root lib.rs:387). filter_toggle rides this lane via its
  Ghost variant → active_fill #2e4d89 (Button.module.css:101-102) — repriced from old
  bg_selected #2a4371, spec-correct.
- 22:10-22:20 Item 1 fields + hosts: App.tree_focus_within + App.menu_armed (Rc<str> host,
  usize); log Panel.branch_focus_within/file_focus_within; stash Panel.list_focus_within;
  commit Panel.focus_within; dialogs Store.focus_within (ONE flag — one card open at a time).
  LANES DONE: project tree (host handler + row fill gate + press→tx.focus host); commit
  change-list (host handler + fill gate + press focus, key per mode); stash (host handler +
  fill gate bg_selected→gated bg_tree_selected/bg_tree_selected_inactive + press focus);
  dialogs select_list (host focusable+tabindex+fw writer; fill gated via new `focus_within`
  param; press→tx.focus(host)). VERIFY calls: commit change-list = GATE (ref Tree.tsx:638 +
  Tree.module.css:76-78 — read verbatim this session); log branches/files = GATE (GitLog.tsx
  :545/:2681 render the SAME focusable `<Tree>`, ref css gates only existed for `.list` and
  `.tree` — both family lanes are focus-gated by construction).
- NEXT: remotes host lane + select_list call sites (pass s.focus_within) → logview branch/file
  host lanes → item 2 arm_entries helper + Menu::selected_fill pins (push_entries sites) →
  tests_h19 → gates.
- 22:20-22:45 Item 1 LANES COMPLETE (check --lib clean): dialogs select_list gets a
  `focus_within: bool` param (5 call sites pass a.dialogs.focus_within; all live inside
  `overlay(a: &App, …)` so the read is direct) + focusable/tabindex/fw-writer host +
  press→tx.focus(host); remotes host same lane (flag read via `d.focus_within`); logview
  branches (`log-branches`) + files (`log-files`) hosts → tab_index(0)+focusable+
  on_focus_within_change writing branch/file_focus_within, row fills gated, press→tx.focus.
  (No tab_index existed on those two hosts before; adding it matches ref Tree tabIndex=0 —
  a11y lane improvement, census: NO test pins their tab order.)
- Item 2 LANDED: `menu.rs::arm_entries_vec` (Item rows: selected(armed==i) + on_hover
  write/clear App.menu_armed keyed by surface host + on_select clear) + `arm_menu` (adds
  `.selected_fill(bg_tree_selected)` pin + on_close clear, folds vec into builder). Wired at
  ALL entry-Vec menu sites: menu-popup strip, project-menu, workbench-gear, stripe-context,
  tw-options (whole surface incl. chained Move To/Resize/Maximize/Hide folded into the vec —
  the trailing chains were REPLACED, verified downstream `.build(k, layer)` intact),
  tabs-overflow, eol, encoding, indent, nav-popup, tasks-popup, tab_context_menu(menu_key
  static), toolbar-context, commit×3 (tree/view/history), logview×10, tree title
  (tw-project-title-menu), tree context menu, stash context, notifview statusbar-widgets
  (import push_entries dropped there). NOT armed (declared census): .item()-chained builders
  (welcome-gear 4897, recent-menu 5159, recent-group-menu 5278, vcs-fallback 7802,
  branches-popup Custom-only 7977, conflict×2, diff popups 12611/12672/12693 use .item
  loops — these ride kit default selected_fill = c.pressed, i.e. the NEW translucent #8
  value: an honest GAP, spec Menu.tsx rows arm blue; listed in docadd as partial coverage),
  menubar top-level (kit menubar lane). Submenu child surfaces inherit the parent look pin
  (kit item/render.rs:985) so their rows ALSO paint bg_tree_selected when selected — but only
  top-level rows carry the shell armed lane.
- cargo check --lib: 0e/0w after import cleanup.
- 22:50 INCIDENT (self-inflicted, RECOVERED): one PowerShell raw-string rewrite of app.rs (fixing
  2 Rc<Kit> deref typos) re-encoded the whole file (Windows-1252/cp936 round-trip mangled ~590
  comment lines + flipped LF). NO logic lost. Recovered byte-exactly: `git show
  HEAD:apps/desktop/src/app.rs` (848,730 B) restored over the file, then ALL app.rs edits
  re-applied via node (byte-preserving; every anchor asserted count==1): P1 fields, P2 init, P3
  stripe #16, P4-P7 + 9 more arm_menu sites, tw-options fold, blanket pin re-run, tests_h19
  re-append. Post-recovery diffstat app.rs 390/48 = the intended shape. LESSON: sources go
  through node/`edit` ONLY, never pwsh text round-trips (the rule said python-utf8/node — the
  violation was mine, caught and fully reverted).
- 22:52 BLANKET PIN: beyond arm_menu, `.selected_fill(bg_tree_selected)` is inserted at EVERY
  shell `Menu::new(...)` chain head (40 sites: app×21, commit×3, conflict×2, logview×10,
  menu×2, notifview×1, stash×1) — including the .item()-builder surfaces the rewriter does not
  fold (welcome gear, recent rows, vcs-fallback, diff popups, conflict). Result: NO menu surface
  can ride the new translucent #8 press token; the #5 pin is universal. Remaining declared
  gaps: keyboard roving index (kit-internal; pointer-only arming) + kit menubar top-level lane
  (shell builds no Menubar).
- tests_h19 (6, real Runtime): h19_tree_selection_follows_focus_within (CLICK WRITE lane +
  blur flip, hf16 discipline); h19_stash_list_gates_selection (fresh = inactive, press flips);
  h19_remotes_dialog_selection_follows_focus (full view, dialog listbox host);
  h19_menu_pointer_armed_row_paints_selection_blue (pointer_move arming → menu_armed(host,0),
  armed row fill == PINNED bg_tree_selected exactly — rest branch render.rs:195 since the shell
  never sets State::Hover; leave clears); h19_stripe_open_hover_shows_selected_only (open+hover
  == selected ONLY, closed+hover still tints, F2 rest intact); h19_pressed_split_and_toggle_
  compensation (kit.c.pressed == bg_toolbar_pressed + dark byte pin #ffffff29 + look.active_fill
  == bg_toolbar_selected + end-to-end Ghost/Small pressed(true) IconButton fill).
- 23:0x GATES: cargo test --lib **561 passed / 0 failed** (555+6, 46.40s; test-run2.log; the
  h16 la..lg + h17b + h18 suites PASSED UNCHANGED = identity, ZERO repins needed — the log lane
  keeps its own field, menu fills were never lib-tested pre-19, stripe F2 rest pin unaffected).
  cargo check --all-targets **0 error / 0 warning** (check-all.log). rustfmt --edition 2024 on
  temp copies: **all 10 changed files IDENTICAL**. cargo build debug → gitrune-desktop.exe
  141,527,040 B, mtime **23:03:22**.
- NEXT: live A/B (before.exe vs 23:03 build, own PIDs, light mode): tree flip, stash gate
  (evidence via log lane — stash tab needs scroll; honest scope), dialog remotes, tree context
  menu move-arm, stripe hover-open, filter chip repriced w/ cite; >=12 checks. Then docadd.txt
  + final report.
- 23:1x LIVE A/B COMPLETE: 3 waves × 9 scenarios × 2 binaries = **18 checks / 0 FAIL**
  (live/results.json; harness pids 22 all exited; **pid 20596 never touched** — Get-Process
  verified, only the user window remains). Oracle note: hf16's shift(spec) formula is STALE
  post-17a (S-1 fixed parse_hex → dumps carry RAW spec hex); results.py documents the identity
  oracle (first eval misfailed 13, corrected → 18/0; observed values were always spec-correct:
  #d0dffe/#e9eaee/#2e4d89/#2a4371…). Scenarios: ta tree click=active both (regression); tb tree
  blur→inactive NEW vs ALWAYS-ACTIVE OLD (bug proof) + hf16 log lane identity; tc menu move-arm
  fill #d0dffe (old bare #00000000) + PNG #c9d8f6 = pin + 3.1% hover veil; uc no-arm-leak;
  td/te stripe hover-open suppressed (new pixel == rest; old Δ15 darker) + F2 rest identity;
  tg dark filter chip #2e4d89 vs old #2a4371 (honest reprice, Button.module.css:101-102);
  ua dialog unfocused #e9eaee (old #d0dffe bug) → th click focuses → active; ub stash inactive.
  Fixture live/shop-rem (robocopy of shop-h7 + 2 remotes + 1 stash + probe file; stash kept via
  pathspec push). git status = ONLY the 10 modified src files — zero git writes, zero untracked.
- docadd.txt WRITTEN (6,578 B UTF-8, ends with EMPTY `- 架构师独立复验：`): per-item verdict
  tables (EXEMPT corrections cited: settings always-active-by-spec, branches/new-popup
  focusable={false} unreachable gate, PR/welcome; gaps declared: keyboard roving pointer-only,
  kit menubar zero consumers), evidence table, incident disclosure, repin list = NONE (identity).
- FINAL STATE: 561/0 · 0e/0w · rustfmt identical (10/10) · exe 141,527,040 B 23:03:22 · live
  18/0 · artifacts %TEMP%\v5h19\{baseline-test,check-all,test-run2,build}.log + live/* +
  docadd.txt + before.exe (untouched, sha verified).
