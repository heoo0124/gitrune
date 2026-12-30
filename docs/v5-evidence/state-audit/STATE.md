# V5 Interaction-State Conformance Audit — shell hover/selected/active/focus/disabled/drag vs reference CSS
**Repo** `E:\AIProjects\gitrune` @ `rune-v5` HEAD `06ade2d` (tree clean at start; read-mostly; NO git writes).
**Exe (audit, pre-fix):** `E:\rust-target\debug\gitrune-desktop.exe` mtime **2026-12-30 06:41:39**
(141,466,112 B; `cargo build -j 2` cached-Finished = current at HEAD; GITRUNE_VERSION unset).
**Exe (post-fix):** same path, mtime **2026-12-30 08:45:48** (GITRUNE_VERSION=`06ade2d+state-audit`).
**Harness:** `%TEMP%\vstate\` (27 scenarios, own-PID taskkill only, user window 18760 never touched,
fresh GITRUNE_RECENTS_DIR per run; demos `%TEMP%\v5demo\shop-h7` pristine + `shop-m12b` merge +
`shop-m12c` conflict; deep-h8 not needed for color lanes; post-fix verify in `vstate` v*/`vstate-post`
ptab/pstripe/pgit). Dumps: `--tree` (+`--snap` 2880×1800 PNGs) 1440×900 scale 2. **Both palettes
covered: default boot = Islands Light cascade (settings.rs:1782 default "light" = reference default,
schema.ts:129 ✓) and dark via seeded `settings.toml theme="dark"`** — NOTE the metrics ledger header
says "Islands Dark"; its own r1 pixels are white islands (#ffffff) — that suite measured the LIGHT
lane under a dark label (cross-check finding for lead; S-1 applies to both lanes identically).
**Machine ledger:** `state.json` (this dir; 3525 element-state rows, 29 scenarios). 56 checks →
**29 exact · 11 known-declared/out-of-scope · 16 ranked rows = 3 fixed this pass + 7 triage
(2 of them safe 1-liners) + 5 minor + 1 SYSTEMIC (S-1, colour pipeline, ranked #1, own wave)**.

## How state colors were measured (method notes)
- `--tree` dumps carry per-element `fill`/`borderColor`/`color` (#rrggbbaa via `Color::hex()`),
  plus `hover:1`, `disabled`, `focusVisible`, `selected` (a11y `states:[...]`). The dump `fill` is
  the BASE fill; hover/press overlays composite at paint → **hover/press parity measured from PNG
  pixels**, selected/active/chip lanes from dump fills, both cross-checked.
- Script schema drives real pointer states: `{"type":"move","key":…}` (hover), `{"type":"down"}`
  held, `{"type":"secondary-click"}` (menus), `{"drag_files":{…}}` (OS drag-over), `{"type":"key",
  "name":"ArrowDown"}` (menu roving focus). Press frames: the dump never reported a `press` field
  mid-hold (overlay is motion-blended; `press` field = `El::press_fill` only) → **press lanes are
  source-read + declared where pixels couldn't isolate them** (honest gaps below).

## S-1 · SYSTEMIC: tokens enter the kit without sRGB decode (ranked #1, triage)
`theme.rs::parse_hex` (:137-149) stores `#rrggbb` as **raw/255** in the r/g/b fields, but rune
`Color` is **linear-light** (`Color::srgb` decodes via `srgb_decode`, color.rs:329-336; `hex()`
re-encodes, :506-522). Every opaque parsed token therefore **renders/paints one gamma step
lighter** than the CSS authority. Real-pixel proof (pre-fix exe):
- caption close hover paints **#e3725d**, spec `--caption-close-hover #c42b1c` (tokens:438;
  enc(196/255)=227=#e3 ✓ the predicted shift);
- dark tree selection dump fill **#718cb2** = enc(#2a4371) (t8); light **#e9f0ff** = enc(#d0dffe)
  (probe); active-tab (F1) post **#f2f6ff** = enc(#e3ebfe) ✓ same law — fixes are LANE-correct,
  hue-correctness is gated on this ruling;
- primary-button hover **#8bb7f2** ≈ enc(#3871e1).
Alpha-only overlays (white/black @ hex alpha, e.g. `#ffffff17`) are **unaffected** (0/255 and
1/255 are invariant) — that's why most HOVER lanes measured exact while SELECTED lanes are off.
A one-function fix (`srgb_decode` per channel, or `Color::srgba_u8`) reprices every color in the
app at once → invalidates all prior color baselines (metrics/hf1-15 screenshots) → **needs a
coordinated lead ruling + re-capture wave, deliberately NOT in this pass**. `rgba()`/`color-mix`
values (`--bg-scrim`, `--accent-hover`) also never parse (skipped), a same-family gap; the
`accent_soft`/`bg_log_current_branch` mixes approximate them by hand (theme.rs:325/:351).

## Oracle (spec sources — full cite chain per row in state.json / oracle-cites-raw.txt)
tokens.css state block :34-36 (hover/selected/selected-strong), :311-314 (control-hover/active/scrim),
:315-317 (accent-soft/branch-hover/accent-hover), :337-340 stripe, :344-348 tabs, :350-352 tree,
:355 list, :356-362 toolbar/button-primary, :374-375 focus-ring(+soft), :438-440 caption; light block
:454-456/:664-666/:674-691/:704; component rules: Tabs.module.css:43-50/:73-76 · Tree.module.css:68-78
/:89-90 · List.module.css:54-63 · Menu.module.css:26-35 + **Menu.tsx:49/:150-155/:188-196 (pointer
enter = active)** · Button.module.css:21-106 (:disabled/:active/aria-pressed) · BarButton:12-21 ·
Input:29-38 · Checkbox:44-55/:70-72/:133-134 · Select:20-29 · TitleBar:60-62/:170-200 ·
ToolWindows:266-283/.stripeGhost:444-459 + 2px accent drop line · WindowGroupTabs:24-37 ·
Welcome:68-77/:102-114/:155-170 · ProjectView.module.css:91-95 .dropTarget · GitLog:107-112/:239-248
/:294 · common.module.css:58-59 · SettingsDialog:48-53 · DiffEditor hover rules · Scrollbar:20-21.
g-rows: g01#8/#51 · g02#3/#52/#58 · g04 tree states · g05#17 · g07 fileRow · g09 lanes · g19 hover-
pause · g21 disabled OK (493 mined rows: `%TEMP%\vstate\gap-state-rows.txt`).
Kit lanes (vendored `rune-kit-core` @fe9b5cf): `Palette.hover/pressed` consumed by
`skin.rs:76-104`, `list_row.rs:347/408`, `menu/item/render.rs:103/191`; `Kit::on` blends;
`FocusRingMetrics::kit` = 2px/offset+2.

## Defect ranking (Δ vs spec; measured pre-fix unless noted; Δ in tokens = wrong LANE not value)
| # | Surface / element | Spec (cite) | Actual (file:line) | Δ / severity | Status |
|---|---|---|---|---|---|
| 1 | **ALL opaque token colors** | tokens.css via `Color::srgb` semantics (color.rs:329) | `theme.rs:137-149` raw/255 | one `srgb_encode` step light, ~40 sites, both palettes (evidence above) | **triage (S-1 ruling + re-baseline wave)** |
| 2 | editor tabs / active pill | `--bg-tab-selected` #233558/#e3ebfe + ring `--border-tab-selected` (Tabs.module.css:46-49, g05#17) | `bg_tree_selected` #2a4371 + `border_strong` (app.rs:9667-68) | wrong lane both modes; border token wrong | **FIXED F1** → dump #f2f6ff=shift(#e3ebfe), border #d4e4ff=shift(#a7c5ff) (v1tab/ptab) |
| 3 | stripe button / OPEN window | `.stripeActive` bg `--bg-stripe-selected` + fg emphasis (ToolWindows.module.css:271-274, g02#46) | **no fill at all** — only glyph ink brighter (app.rs:9033-9045; dumps s4/t8/probe all `fill:#00000000`) | active legibility = ink only; reference is a clear plate | **FIXED F2** → fill #00000020 exact (v1tab/v2stripe; dark lane = #ffffff29) |
| 4 | git/commit content tabs / active | same `.selected` pill (Tabs.module.css:46-48 compact, GitLog.tsx:173) | no fill (commit.rs:3302/3370; measured u6 `git-tab-log fill #00000000`) | active tab invisible except ink | **FIXED F3** → #f2f6ff (v3git/pgit) |
| 5 | menu rows / pointer- or keyboard-active | `.active` = `--bg-tree-selected` for BOTH pointer-enter and keys (Menu.module.css:29-31 + Menu.tsx:150-155/188) | grey overlay only (`c.hover`; u2 hovered row pixel #f3f4f4, no row shows #e9f0ff while armed) | hover≠active parity lost on every menu (kit `render.rs:103` selected_fill=c.pressed IS the right blue — the shell's rows never reach it) | triage: RowHover→`selected` policy or per-item `.selected(is_active)`; multi-site |
| 6 | log rows / selection + HEAD | selected = `--bg-tree-selected-INACTIVE` until `.list:focus-within`; HEAD = **no bg**, bold subject (GitLog.module.css:242-248/:294) | selected → ACTIVE blue; **HEAD row → inactive blue** (logview.rs:558-561 `is_head`; u6: row0 #f5f6f7=shift(#e9eaee), row1 #e9f0ff) | two swapped lanes; head tint is visual noise the reference never paints | triage (bundle with #7 focus model; head-fill removal alone = 1 line) |
| 7 | tree/settings/dialog rows / unfocused selection | `.selected` without focus = `--bg-tree-selected-inactive` (Tree.module.css:72-78; List.module.css:62-63) | always the ACTIVE blue; no focus bookkeeping (menu.rs:372-378, settings.rs:3608, dialogs.rs:972) | inactive-vs-active shades never appear (u2: right-clicked row stays #e9f0ff under the open menu) | triage: App-level focused-pane flag (window_active pattern exists) + lane swaps |
| 8 | kit buttons / press lane (`:active`) | `--bg-toolbar-pressed` #ffffff29/#00000020 TRANSLUCENT (Button.module.css:69/:95, BarButton:18) | `Palette.pressed = bg_selected` OPAQUE selection blue (theme.rs:478→skin.rs:80/:84) | ghost/icon press paints a solid blue plate, wrong family; field is dual-purpose (toggle-active + ListRow-selected) so a swap moves #5/#10 semantics too | triage (lane-mapping decision; my first F3 pick reverted for exactly this) |
| 9 | primary (Submit) buttons / rest+hover | REST `--bg-button-primary` = accent, HOVER `--bg-button-primary-hover` = mix(accent 86%, fg-strong) — light DARKENS, dark LIGHTENS (tokens:317/:361, Button.module.css:34-41) | rest pad-pixel **#c1d9f8** (accent washed by the Submit sheen+`submit_hover` alpha lane; x1rest), hover **#8bb7f2** ≈ pure accent (x2hover) — the pair is shifted upward; spec pair (shift-compensated) #81b2f1 → #78a6e2 (light) | rest never shows the brand accent solid; hover Δ wrong magnitude/direction per mode | safe candidate (theme.rs:455-458 2-constant band `bg_accent`/mix) — deferred, cap used; follow-up #1 |
| 10 | caption Close / pressed | `.captionClose:active` #b3271a (TitleBar.module.css:198-200) | `.hover(caption_close_hover)` only, **no `.press()`** (app.rs:6355); token `caption_close_pressed` parsed but zero consumers (theme.rs:296) | dead token + missing state | safe candidate (1 line) — deferred; follow-up #1 |
| 11 | dialog scrim | `--bg-scrim` rgba(0,0,0,.45)/light .16 (tokens:313/:666) | `scrim = bg_popup.alpha(0.6)` → **white** veil (theme.rs:481; u4 dump `#ffffff99`) | polarity inverted (lightens instead of darkens); backdrop itself = declared in-app-card model (D-58 family) | triage with S-1 (needs `rgba()` parse; not a constant swap across modes) |
| 12 | commit (Local Changes) file rows / hover | `.fileRow:hover` = `--bg-hover` #2e2f30/#ededed SOLID (common.module.css:58-59) | `bg_tree_hover` 3-6% overlay (commit.rs:2003) | hover ~½ strength of spec in light (measured #f5 vs #ed family) | minor · 1-liner · bundle follow-up #2 |
| 13 | log rows / hover | `.row:hover` = `--bg-tree-hover` (GitLog.module.css:239-240) | `bg_toolbar_hover` (logview.rs:567 — 9% vs 6% white) | stronger hover than spec | minor · same bundle as #12 |
| 14 | caption Close / hover ink | `.captionClose:hover` fg `--fg-caption-close-hover` #ffffff (tokens:440) | glyph stays `fg_strong` (#000 light / #dfe1e5 dark) (app.rs:6354) | dark-on-red / grey-on-red instead of white | minor · 1-liner · follow-up #1 |
| 15 | welcome drop overlay | border `2px DASHED` accent (Welcome.module.css:109, g01#51) | solid 2px accent (app.rs:6205; rune `El` has no dashed border) | dash pattern lost; inset/radius/bg/color ✓ (u1-era pixel: overlay mounted, bg 88% exact) | minor (kit primitive gap — declare or custom paint) |
| 16 | stripe active+hover | `.stripeActive:hover` = selected bg ONLY (:272-274) | F2 plate + toolbar-hover overlay stack | slightly darker when hovering the open button | minor (press/hover policy line) |

## Measured-EXACT headline rows (29 total, selection)
Tree row hover ✓ both palettes (light px #f7f7f7-ish shift of white@3% ✓; dark #ffffff10 ✓) ·
tree selected lane ✓ (F1-style dumps; hue = S-1) · welcome recent-row selected = `bg_selected.mix
(bg_island,30%)` = **the reference color-mix 70/30 exactly** (Welcome:168; app.rs:5224) · nav hover/
selected lanes ✓ (:68-77; v5nav dark #718cb2=shift(#2a4371) ✓ lane) · tab hover `--bg-toolbar-hover` ✓
(t3/u7 black@7% pixel ✓) · stripe hover value ✓ (toolbar-hover ≡ stripe-hover in both base themes) ·
status items hover ✓ (BarButton:12) · title-bar widgets/gear/menubar hover ✓ (:60-62/:170-172) ·
caption-close hover LANE ✓ (#c42b1c→#e3725d, S-1 noted) · filter chips active `--bg-toolbar-selected` ✓
(logview.rs:423, GitLog:101-105) + hover ✓ · branch-popup "current" chip `--accent-soft` 16% ✓
(branches/BranchWidget:229 lane) · new-popup rows select+hover ✓ List lanes (menu.rs:1311-1312) ·
settings tree selected ✓ (always-active = spec here, SettingsDialog:48-50) + dirty accent ✓ (:52) ·
dialog list selection = `--bg-list-selected` alias ✓ (dialogs.rs:972/1284) · PR rows ✓ · conflict
rows ✓ · excluded-row wash ✓ · cut opacity 0.45 ✓ · balloon hover-PAUSE behaviour ✓ unit-pinned
(`w8_fade_countdown_respects_hover_and_focus`; paint: none in spec either ✓) · drop-overlay inset 8/
radius 10/2px/bg 88% ✓ · menu disabled rows: a11y `disabled` flag ✓ + no-hover routing ✓ (u2:
paste/find/replace) · kit focus ring width 2px ✓ (`FocusRingMetrics::kit`; offset sign varies — see
gaps) · accent-hover mix math ≈ via alpha 0.85 (theme.rs:458) directionally matches dark-mode intent ✓
(rest of S-6/#9) · light+dark cascade switch (theme toggle) ✓ both state lanes re-parse · `bg-scrim`
NOT used by reference backdrop (Dialog:10 transparent) so card-host veil = declared shell model (D-58).

## Known-deviation cross-check (not re-flagged)
D-58 in-app card hosts (their EXISTENCE; #11 is polarity only) · D-79 always-visible stars (reference
hides until hover, Menu/branch rows) · g02#58 header corner-actions always rendered (fade-in absent) ·
stripe badge = count text not 13px pill (hf8 B-table) · "选中行 color-mix 近似" (v5-log:13 — welcome
lane now measured EXACT vs spec; no longer approximate) · kit type-scale lh 20/12 (hf14) · font
Segoe-UI substitution · compact-mode chrome band · plugin palettes (solarized/one/hc) skipped by
design (theme.rs header) — their state tokens (`--palette-hover/-selection` :1024-1040) unexercised ·
no internal tree-node DnD at all (g04 drag rows = feature gap, not state-color) · single-window shell
→ `--bg-tab-selected-inactive` / `--bg-tree-selected-inactive` WINDOW-focus half unreachable (the
PANE half is #7).

## Fixes applied (3 of 3 cap; each = colour-lane swap + real-Runtime test)
1. **F1** `app.rs:9667-9668` active editor-tab `fill`/border → `bg_tab_selected` +
   `border_tab_selected` (+2 parsed tokens, theme.rs) — `sa_active_editor_tab_uses_the_tab_selected_lane`
   (laid-out `ElementInfo.fill`/`border_color` equality). Live: v1tab/ptab #f2f6ff / #d4e4ff.
2. **F2** `app.rs:9065-9068` stripe OPEN button `.fill(bg_stripe_selected|TRANSPARENT)` —
   `sa_stripe_open_button_paints_stripe_selected` (active=#00000020 exact vs CSS, inactive bare ✓).
3. **F3** `commit.rs:3302/3370` git + commit active tab pill → `bg_tab_selected` —
   `sa_git_tab_active_pill_is_tab_selected` (+ hex pins `#233558/#2e4d89` dark tokens). Live v3git ✓.
All three are **lane** fixes: correct token per state per the CSS; they stay valid under the S-1
ruling whichever way it lands (tests assert token equality, not hex literals — gamma-proof).
**Gates:** `cargo test --lib -j 2` **536 passed / 0 failed** (533 baseline + 3; tail in
`%TEMP%\vstate\test-run2.log`), `cargo check --all-targets` **0 error / 0 warning**, rebuild mtime
**08:45:48**, `git status` = exactly the 3 fix files + this archive dir; **NO git writes, NO commits**.

## Can't verify headlessly (honest rows)
Press frames (#8/#10 live Δ): the runtime's press overlay animates (motion spring) and the dump
exposes no `press` field for `.hover()`-lane elements → press parity is SOURCE-read (skin.rs
`k.on(c.pressed, …)`) + declared. Focus-visible rings (2px `--focus-ring` offsets, Input:31-33 double
ring, Tree `.lead` inset half-ring :89): `focusVisible` never true in pointer-driven dumps; Tab-chain
drills weren't scripted this pass (kit ring width ✓ source; offset policy ±2 vs −2 = real divergence,
row-able for next pass). Multi-window inactive tab shades. Scrollbar thumb hover (`Scrollbar:20-21`,
kit-owned draw, no element). Menu submenu-open cross-highlight timers (120/200 ms). Drag ghost styling
(shell has no stripe-ghost drag layer — D-76 neighbourhood). Tooltip `--dur` fades. dark-hc/solarized
state lanes. Balloon countdown during hover verified ONLY by the unit lane (pointer-pause wiring
exists via `on_press`-lane handlers, no live paint check).

## Top-3 recommended follow-up slices
1. **S-1 colour-pipeline ruling** (rank #1 + #11 unblocked by it): one `parse_hex`→`srgb_decode`
   decision (+`rgba()`/`color-mix` parse so `--bg-scrim`/`--accent-hover` stop being hand-mixed),
   then a full re-baseline wave: re-shoot hf1-15 + metrics evidence, re-pin every color assert
   (~30 in theme/app tests). Highest user-visible fidelity gain of the entire V5 gap program;
   needs coordinated timing, not a drive-by.
2. **Button/press lane bundle** (#8 decision + #9 + #10 + #14): theme band `submit_hover →
   accent.mix(fg_strong,.14)`, caption `.press(caption_close_pressed)` + white hover ink, and a
   kit-lane ruling for `Palette.pressed` (per-control skin overrides vs palette swap; today
   `:active` = solid selection plate). All 1-2-line each once the lane map is decided.
3. **Focus-aware selection shades** (#5 + #6 + #7 + #13): App-level "which list/menu/pane holds
   keyboard focus" (mirror `window_active`), inactive shades on tree/settings/dialog rows, log
   selected→inactive + head-no-fill, menu pointer-row→`.selected` blue (Menu.tsx semantics), and
   the two 1-line hover-lane swaps folded in (#12/#13). Largest remaining visual-family delta.
