# HANDOFF-h22 — hf22-editorpolish (live)

**Job** (lead, 2026-12-31): two shell-side follow-ups from
`docs/v5-evidence/edstate-audit/EDDIT.md`.

- Repo `E:\AIProjects\gitrune` branch `rune-v5` HEAD `6162f59`, tree clean at start.
- Baseline `cargo test --lib` = 566 passed.
- Rules: NO git writes; cargo `-j 2` + `CARGO_TARGET_DIR=E:\rust-target` from `apps\desktop`;
  python-utf8/node edits only; rustfmt temp copies only; `%TEMP%\v5h22` prepared first;
  before.exe snapshot first; OWN PIDs only (user window pid 11568 NEVER); status line every
  turn with flushed artifact; small batches.

## Environment facts

- `%TEMP%\v5h22\` created.
- `before.exe` = copy of `E:\rust-target\debug\gitrune-desktop.exe`
  mtime **2026-12-31 02:00:21**, size **141,552,128 B**,
  sha256 `C9487192C70905DD55D43EF90C15F04B037668758B9742E68448D672E52D6593`
  (= the EDDIT post-fix F-A/F-B/F-C exe, canonical 02:00:21 confirmed).

## Item 1 — EDDIT #13: editor selection PANE-inactive lane

Reference: `cm/theme.ts:179` — `:not(.cm-focused)` selects the inactive shade even while the
WINDOW is focused. F-A (hf21) wired only the WINDOW-inactive half via
`SelectionStyle::new(active).inactive(inactive, None)` + `pick(window_active)`
(app.rs `editor_lanes()` 13120, wired at `editor_host()` 9984-9989).
Need: per-pane focus-within bool (hf19 pattern) ANDed with window-active into `pick`.

**Kit findings (rune @ fe9b5cfd54 checkout, verified):**
- `rune-el/src/el/selection_style.rs:11-49` — `SelectionStyle{active,inactive}` + `pub fn pick(bool)`
  (doc(hidden) but callable). `new(h)` sets BOTH halves to h; `.inactive(h2,None)` overrides.
- Paint lanes call pick per-element: `rune-runtime-paint/.../snapshot/text/field.rs:515`
  (input fields) `pick(window_focused && e.focused)`; `:737` + `content/text/field.rs:110`
  (selectable text / browse) `pick(window_focused)`; mark-ranges lanes use `pick(true)` only.
- The CodeEditor's `code` text is a SELECTABLE text el (`code_editor/source.rs:309-313` forwards
  `selection_style`), so its selection half is `pick(window_focused)` — kit never ANDs the pane.
- **Conclusion: SelectionStyle CAN carry the pane half shell-side**: feed the pair conditioned on
  the pane focus-within flag — pane focused → (active, inactive) as today (kit ANDs window);
  pane unfocused → (inactive, inactive) → paint is inactive regardless of window. No kit change
  needed; NOT a STOP case.
- Host: shell renders ONE editor island (active pane only, app.rs:8701/9622; no LayoutNode paint),
  host key `editor-host` (9946). Pane flag stored per pane id in `App.editor_focus_within`
  (HashMap<String,bool>), handler on the host col (cm root semantics: find-panel focus keeps the
  pane focused, cm focusin bubbles — theme.ts:179-182 gate is root `.cm-focused`).

## Item 2 — EDDIT #10: find matches painted in the field

Reference: match bg `#ba9752`/`#fee6b1`, current `#f2c55c`/`#fcd47e` + ring
(tokens.css:378-380 / :707-709; `cm/theme.ts:18-35` = `.cm-searchMatch` /
`.cm-searchMatch-selected`). Find bar chrome already exact; matches never painted
(`find_apply` app.rs ~1166 only steps the selection).
Plan: `editor::find_all` ranges → `El::text_highlights` (surface.rs:494) on the CodeEditor.

Status: reading the find model + kit text_highlights API.

## Log

- t1: env ready, before.exe snapshot done, EDDIT rows #10/#13 read, F-A wiring located.

## Probe findings (probe_h22, app.rs temp module; runs 5-8 logged, probe-run8 final)
- `on_focus_within_change` on a NON-focusable wrapper column DOES fire on child focus/blur
  (fw true on editor tap/drag, false on tapping an outside Button) — hf19 host pattern works
  with no extra focusable attribute.
- CodeEditor selection paint (role "selection") exists ONLY while the inner `input` node is
  focused: tap-away keeps anchor/focus in state but paints NOTHING (kit gate
  `e.focused || menu-held` — rune-runtime focus/query.rs:580-589). Window-blur keeps the
  quad via pick(false) (F-A live pixels proved this half).
- => EDDIT #13 exact ("dim the live quad to the inactive shade") is NOT expressible through
  SelectionStyle alone (quad vanishes pane-blur). CLOSEST HONEST LANE (chosen): paint-only
  stand-in — when the pane flag is false, attach TextHighlight(anchor..focus,
  --bg-editor-selection-inactive) to the CodeEditor; the real selection stays hidden by the
  kit, the field shows the dimmed quad exactly like :not(.cm-focused). Window-inactive half
  stays native. Residuals for docadd: (a) find-panel-focused state (pane fw=true, code
  input unfocused) paints no quad where cm keeps the ACTIVE shade — current-match lane from
  Item 2 covers the visual; (b) stand-in is paint-only (no ink change; ours is ink-None too).
- `El::text_highlights` on CodeEditor paints role "highlight" fills (verified #ba9752ff
  pixel-identical to token bytes, even pre-focus) — Item 2 fully expressible; .ring()/.color()
  available for the current lane.
- SelectionStyle::new(active).inactive(inactive,None) + pick are pub (doc(hidden) but usable;
  hf21 F-A test already calls pick).

## Design (locked)
- Item1: `App.editor_focus_within: BTreeMap<String,bool>` keyed by PANE id (host col
  "editor-host" = the cm-root analogue: find bar is its child => panel focus keeps pane
  focused, ref cm theme.ts:179-182); editor_lanes(t, pane_focused) -> stand-in flag path;
  CodeEditor .text_highlights(stand-in when !pane_focused && a<b).
- Item2: editor.rs `find_lanes(text,opts,sel) -> Vec<FindLane{start,end,current}>` (pure,
  unit-testable); app.rs maps lanes->TextHighlight: match bg --bg-search-match + fg
  --fg-search-match + radius 2 (cm theme.ts:22 borderRadius 2px); current lane
  --bg-search-match-current + ring mix_srgb(current 60%, fg-strong 40%) width 1
  (theme.ts:34 outline color-mix); new theme field bg_search_match_current (tokens:379/:708).
- Tests: +4 (2 Item1 real-Runtime pane flip incl. stand-in quad color; 1 Item2 real-Runtime
  find quads + step-1 stronger lane; 1 unit find_lanes).
- Live A/B vs before.exe via --script/--tree + PNG pixel arms.

## Completion log (finisher hf22b, 2026-12-31 04:56:46)

- Took over RED: `test-h22-5.log` E0609 (`no field tree_selection on App`, debug line
  app.rs:19062) + `test-h22-4.log` assertion panic. Found the E0609 had ALREADY been fixed
  in-place (final source asserts `editor_focus_within.get("pane1")` + the `h22_paint_roles`
  snapshot reader); runs 7/8 + fresh full `cargo test --lib` = **570/0** confirm
  (`cargo-test-lib-final.txt`, raw UTF-8 tail). No production-lane change was needed.
- `find_lanes` audit: HANDOFF said editor.rs — it actually lives **app.rs:13195**
  (`pub(crate)`, wired at editor_host ~10016 through `find_match_paint`); editor.rs untouched
  (git diff = app.rs + theme.rs only). Implementation matches the locked design: Item1
  `editor_lanes(t, pane_focused)` + `editor_stand_in(t, view_focused, sel)` +
  `editor_focus_within: BTreeMap<String,bool>` host writer on `editor-host[-<pane>]`;
  Item2 find lanes -> `.text_highlights` chain (match `--bg-search-match` + ink,
  current `--bg-search-match-current` + `mix_srgb(current, fg_strong, 0.4)` ring 1px,
  radius 2).
- b-series rc=2 root cause: script step `name:"Return"` -> kit `unknown key Return`
  (tooling/script.rs:379; named_key_from_str only knows dom/script name `"Enter"`;
  key_table.rs:104). NOT the `--at` splice (a-arms share the template, rc=0). Fixed in
  `driver_b2.py` (name "Enter"); all four b legs rc=0 with trees+PNG.
- One rustfmt-parity edit: `find_paint` reformatted to the `--check`-canonical form;
  temp-copy `--check` hunk-signature diff vs HEAD baseline now **0 new churn** (57 == 57
  pre-existing repo-wide hunks); theme.rs exit 0. Never ran cargo fmt with file args.
- Rebuilt final exe AFTER the edit: 04:50:57, sha256 F7BF9BC6…B4DF (after.sha256 updated);
  re-ran ALL post arms on it (`driver_post.py`) + full `cargo test --lib` + `cargo check
  --all-targets` (0e/0w, check-final.log) from the final source.
- Unified live verdicts `verdicts.py` -> `results.json`: **19 checks / 0 FAIL**, incl.
  pre/post pixel deltas a2 #f7f8f9→#c9e3ff, a3 #212326→#1d3460, exactly-one stand-in
  marks with token fills, b-arms 34 plain + 1 current + 1 stand-in coexistence, pre
  sides zero marks, a1 active-quad regression guard #a6d2ff both sides, 10/10 rc0 legs.
- docadd.txt evidence table filled with final numbers (570/0, 0e/0w, 0-churn rustfmt
  parity, exe hashes/mtimes, live deltas) + driver-fix + E0609 notes; kept the required
  section title, residual list, and the EMPTY `- 架构师独立复验：` last line.
- Rules held: no git writes (status still ` M app.rs` / ` M theme.rs`, 6162f59 untouched),
  edits via node/python UTF-8 only, own PIDs only (user window 11568 never touched).
