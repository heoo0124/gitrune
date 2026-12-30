# V5 Editor/Diff/Console Text-State Conformance Audit — shell lanes vs the CodeMirror-era token spec
**Repo** `E:\AIProjects\gitrune` @ `rune-v5` HEAD `78d5ddb` (tree clean at start; read-mostly; NO git writes).
**Exe (audit, pre-fix)** `E:\rust-target\debug\gitrune-desktop.exe` mtime **2026-12-31 00:24:35**
(141,466,112 B = current at HEAD; snapshot `%TEMP%\vedit\before.exe`).
**Exe (post-fix)** same path mtime **2026-12-31 02:00:21** (141,552,128 B, `GITRUNE_VERSION=78d5ddb+edstate-audit`).
**Harness** `%TEMP%\vedit\` (26 scenarios; own-PID taskkill only; user window 13192 NEVER touched; fresh
`GITRUNE_RECENTS_DIR` per run). Demos: `%TEMP%\v5demo\shop-h7` (pristine) + new scratch `es-demo`
(18-line `app.py`, 3-hunk dirty diff with word fragments, no remote → console err lane; created by
this audit, deletable). Dumps: `--tree` (+2880×1800 PNG) at 1440×900 scale 2. **Both palettes**
(default boot = Islands Light; dark via seeded `[appearance] theme="dark"`).
**Pipeline note:** unlike the state-audit era, hf17a/b closed S-1 (9dad717/2518730) — tokens enter via
`rune::hex` sRGB decode, so **measured PNG pixels read the spec hex bytes directly** (no `enc()` shift
to compensate; every Δ below is byte-space).
**Machine ledger:** `eddit.json` (34 rows). Checks → **10 exact · 5 rows fixed this pass (3 fixes) · 9
defect rows to the ledger · 6 absent-feature rows · 4 n/a**. Ranked defects and full per-lane tables below.

## How the colors were measured (method, mirroring STATE.md)
- `--tree` dumps carry per-element `fill`/`color`/`borderColor` (`Color::hex()`) and, for text fields,
  `caret`/`selection` geometry (`code-editor` keeps them `null` — the caret/selection INKs are not
  dumped, so they are measured from PNGs). The dump `color` of a text element = its effective ink
  (this is what pinned the diff-number fix live: `editor-host-tab-l0-nold color #aeb3c2ff`).
- PNG probes take the **mode color** of a rect (glyph AA can't flip a mode over 2k samples) and
  **transition scans** (runs of non-background pixels) to isolate caret strokes and 3px stripes.
- States driven by real scripts: `{"type":"key","name":"Home","shift":true,…}` (selection),
  `{"focus":false}` (window blur → inactive lane), `{"type":"tap"}` + blink-phase pairs (`--at 6.0/6.2`),
  `{"type":"double-click","key":"tree-row-2"}` (open file), hf13's `stripe-commit → commit-label-1`
  (diff tab), `--evidence-action vcs.fetch` (console cmd/out lines), `key f cmd:true` (Ctrl+F find bar).
- Oracle = same checkout (`src/styles/tokens.css`, `src/editor/core/cm/theme.ts|highlight.ts`,
  `src/features/vcs/cm.ts|DiffEditor.module.css|GitLog.module.css`, `src/ui/LogPane.module.css`,
  `global.css::selection`), raw lines in `oracle-cites-raw.txt`; kit side read at the pinned rune rev
  (`fe9b5cfd54`, clean).
- **Honest gaps:** editor caret/selection ink can't be read from dumps (PNGs only); console `err`/`info`
  live lines didn't land inside the run window (spawned git thread) — pinned by source-match + the w9
  unit lane instead; diff `find` overlay and ANSI terminal palette don't exist shell-side (feature rows).

## Defect ranking (Δ vs spec, measured pre-fix; both palettes unless noted)
| # | Surface / lane | Spec (cite) | Actual (file:line) | Δ / severity | Status |
|---|---|---|---|---|---|
| 1 | **editor syntax inks** | `--syn-*` per kind, both palettes (tokens.css:111-165/:516-570 via cm/highlight.ts:32-98) | kit `SyntaxTheme::from_kit` derives oklch hues from `text_base` (syntax/theme.rs:43-71); shell never calls `.syntax_theme()` (app.rs:9963-9990) | entire token FAMILY off: light keyword measured **#522d74 purple vs spec #0033b3**, string/comment/etc. same story — the biggest visible editor-color gap | **triage = FEATURE (rank-1)**: needs a `SyntaxTheme::from_tokens(t)` builder + ~15-token parse; NOT a constant swap |
| 2 | editor canvas + gutter surface | `--bg-editor`=island **#ffffff/#191a1c** (tokens:395/:673; cm/theme.ts:126,217) | kit paints `k.c.bg_base` = `bg_elev` **#f7f8f9/#212326** (theme.rs:669; code_editor source.rs:394) | whole editor island one surface-tone wrong in BOTH palettes (+diff viewer root expects `--bg-app` #fff/#191a1c — divider exact, its surround not) | triage: shared `bg_base` lane (buttons/menus ride it) → needs an editor-surface setter or a scoped override wave |
| 3 | editor current-line band | opaque **#f5f8fe light / #1f2024 dark** (tokens:37/:457; cm/theme.ts:131,184-193) | kit `active_line_bg` = `hover` alpha-clamped overlay (gutter.rs:187-189) → **#0000000a light / #ffffff12 dark** overlays | light: grey #edeeef wash, **no blue**, ~4× too weak; dark near-exact (#303234 vs #1f2024 ≈2 steps) | triage: no kit band-color setter → same kit-api bundle as #2 |
| 4 | editor selection (active + inactive) | **#214283/#a6d2ff** active, **#1d3460/#c9e3ff** window-inactive (tokens:177-178/:581-582; cm/theme.ts:132-134,179-182; global.css:164) | kit default `k.selection()` = `text_accent`@30% (helpers.rs:212-214) — measured **#bbcae7 light** (accent washed), dark blend #313335→#445471 | wrong LANE + wrong family + no inactive half | **FIXED F-A** (both lanes wired; pixels now exact: #a6d2ff/#c9e3ff/#214283) |
| 5 | editor caret ink | **#ced0d6 dark / #000000 light** (tokens:170/:574; cm/theme.ts:40-41) | kit default caret = `text_base` ink → dark **#dfe1e5** (1 step + wrong token), light coincident | dark caret visibly too pale; light only right by coincidence | **FIXED F-A** (`.caret_color(t.caret)`; dark pixel now #ced0d6 exact) |
| 6 | diff 3px change stripe | FULL `--diff-*` per kind on **every** changed row, fine=40% over bg-app (cm.ts:351-353/:365-366) | shell paints the **stripe trio** (`--diff-*-stripe`) and only on the caret's chunk (app.rs diff_stripe) | lane Δ (light added bar #aadeaa vs #bee6be family) + gating Δ (reference bars ALL changed rows; the caret-chunk bar is a shell model) | ledger (3-constant swap is trivial but the GATING is the reference half — bundle; see follow-ups) |
| 7 | diff word pills | `--diff-* @85%` over the @28% line tint (cm.ts:374-376,387-389) | shell used the **stripe trio** as pill bg (app.rs word_bg 13097) | measured added pill **#aadeaa vs spec #c5e9c5** (light, composited) — visibly the wrong green/grey | **FIXED F-B** (post #c5e9c5/#dadada = spec @85 exact) |
| 8 | diff gutter number ink | `--fg-gutter` **#4b5059/#aeb3c2** (cm.ts:337-339) | `fg_faint` **#5f6269/#9fa2a8** (app.rs diff_num 13017) | one lane off in both palettes | **FIXED F-C** (live dumps now #aeb3c2/#4b5059) |
| 9 | editor line-number ink (+active) | **#4b5059 / current #a1a3ab** (tokens:171-172; cm/theme.ts:128-129,231) | kit numbers = `text_faint`/`text_base` (gutter.rs:431/439) → light #9fa2a8, dark #5f6269; caret-row number NOT brighter by ink | same wrong-lane family as #8 but **kit-api gated** (no number-ink setter) | ledger (bundle with #2/#3 kit bundle) |
| 10 | find-bar match painting | match bg **#ba9752/#fee6b1** + current **#f2c55c/#fcd47e** + ring (tokens:378-380/:707-709; cm/theme.ts:18-35) | find BAR chrome exact (#f7f8f9 = --bg-editor-inline light, tokens:604; counter ink --fg-muted exact) but **matches are never painted in the field** — Enter only steps the selection (app.rs find_apply 1166) | feature gap (painting), not a color bug; the one pill site that exists (welcome speed-search app.rs:4754) is EXACT | ledger → FEATURE bundle |
| 11 | editor bracket match | flat **#43454a/#93d9d9**, weight bold dark only (tokens:181-183) | kit `border_focus` α.24/.16 veil + ring α.55/.45 (view.rs:417-426) | translucent accent veil + ring vs flat neutral token | ledger · kit-api |
| 12 | word-highlight / whitespace / indent guides / fold chips | #373b39/#edebfc · #6f737a/#b5b7bd · #323438/#ebecf0 · #393b40/#e9f5e6 (tokens:184-190/:588-594; theme.ts) | ABSENT (no extension wired; kit has no primitives) | feature gaps | ledger → FEATURE bundle |
| 13 | editor selection PANE-inactive | `:not(.cm-focused)` → inactive shade even in a focused window (cm/theme.ts:179) | needs an editor focus-within flag (hf19 pattern) | minor, bookkeeping | ledger → policy wave |
| 14 | gutter hairline (light) | #ebecf0 (tokens:173/:577) | border lane #e9eaee (2 steps; dark exact) | cosmetic | ledger |

## Measured-EXACT headline rows (10)
Diff line tints @28% **byte-exact both palettes** (`#bee6be47`/`#d6d6d647`/`#29443647` fills; the W6
"approximation" NOTE in theme.rs is CLOSED — cm.ts:361 fine variant IS 28%) · diff divider `--bg-app`
+ `--border` exact both palettes · collapsed band `--bg-elev`+`--fg-subtle` exact · console cmd/out/err/
info/time/empty = 5 lanes exact (d3/d4 dumps: cmd #000000 light / #d1d3d9 dark = --fg-emphasis; time
#9fa2a8/#5f6269 = --fg-faint; builder source-exact for err/info, unit-pinned w9) · find-bar inline bg +
counter ink exact · welcome speed-search search-match pills exact (`--bg-search-match`/`--fg-search-match`)
· diff-tab toolbar actives on `--bg-toolbar-selected` #d0dffe exact (side-effect cross-check) ·
post-F-C number inks exact both palettes.

## Known-deviation cross-check (not re-flagged)
Self-rendered editor via kit CodeEditor instead of CodeMirror = declared model (v5-log W4; editor.rs:14) —
this audit priced only the LANES the model can already carry · diff = own renderer (v5-log:110 §1-5 ruling)
· ROW_H 22 ruling (hf13) untouched · caret MOTION/blink prefs = Settings lane, W14 · D-28 (console logs gh
too) unaffected · plugin palettes (solarized/one/hc) skipped by design (theme.rs header) — their
`--palette-*` editor overrides (:1004-1213) stay unexercised · g-data NOTE rows for find/replace bar
geometry already pinned in W4 (colors verified exact here).

## Fixes applied (cap 3, each = lane/constant swap + real-Runtime test; token-equality style, gamma-proof)
1. **F-A** editor caret + selection: `theme.rs` parses `--caret`, `--bg-editor-selection`,
   `--bg-editor-selection-inactive`; `app.rs editor_lanes()` + `CodeEditor::caret_color().selection_style()`
   (rune `SelectionStyle` carries BOTH halves — the WINDOW-inactive half needed no bookkeeping, the kit
   picks by window focus). Test `eddit_editor_lanes_are_the_text_state_tokens` (+ live pixels: light
   #a6d2ff active, #c9e3ff on blur, dark #214283, dark caret #ced0d6).
2. **F-B** diff word pills: `word_bg` stripe trio → `--diff-* @85%` (cm.ts:374-376). Test
   `eddit_diff_word_pills_use_the_change_color_family` (family equality + stripe-off + line@28 ordering).
3. **F-C** diff gutter ink: `diff_num` `fg_faint` → `t.fg_gutter` (`--fg-gutter` parsed). Test
   `eddit_diff_gutter_numbers_ink_fg_gutter` — laid-out `ElementInfo.text_color` readback BOTH palettes
   (dark #4b5059, light #aeb3c2).
**Gates:** `cargo test --lib -j 2` (apps/desktop workspace) **566 passed / 0 failed** (563 baseline + 3;
raw tail `%TEMP%\vedit\test-run3.log`; the workspace-wide `cargo test --lib` from the repo root shows an
ENVIRONMENTAL pre-existing `ide-fonts::lists_installed_families` failure — machine font list grew past the
pinned sample, unrelated to this diff and untouched by it). `cargo check --all-targets` **0 error /
0 warning**. `cargo build -j 2` → 02:00:21 exe. No `cargo fmt` with file args (HEAD is not fmt-clean;
declared) — added lines hand-formatted, U+FFFD scan = 0.

## Triage ledger (NOT fixed here — needs waves)
- **Syntax theme bundle (rank-1, FEATURE):** parse the `--syn-*` set (15 kinds cover 95% of the reference
  map) + `SyntaxTheme::from_tokens` + one `.syntax_theme()` call — biggest visual win in this surface.
- **Kit editor-color bundle (#2/#3/#9/#11):** needs rune setters (editor surface bg, current-line band
  color, number ink, brace pair color/weight) — file upstream ask; until then these lanes are pinned
  wrong by construction.
- **Editor focus-within selection (#13)** = hf19 policy pattern, second wave.
- **Find-match painting + diff find + word-highlight + invisibles + indent guides + fold chips (#10/#12)
  = FEATURE wave** (kit overlay primitives: `El::text_highlights` on CodeEditor exists — surface.rs:494
  — so find-match painting is buildable shell-side without upstream).
- Diff stripe gating (#6): reference paints the 40%-mix bar on every changed row; shell rides a
  current-chunk-only bar on the stripe trio → color-swap is 3 constants but keep it with the gating
  ruling.
