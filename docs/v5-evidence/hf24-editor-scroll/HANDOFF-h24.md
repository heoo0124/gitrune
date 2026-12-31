# HANDOFF-h24 — editor scrollbars + wheel (user P0 2026-12-31 09:37)

STATUS turn1: recon done; fix design pending viewport-mode check. Artifacts: this file. before.exe verified mtime 2026-12-31 06:51:09 (%TEMP%\v5h24).

## Verified facts (pinned rev = cargo checkout fe9b5cf, matches E:\AIProjects\rune working tree line-for-line)
- `rune-kit-core/src/code_editor/surface.rs:93` default `scroll_bar: EditorScrollBar::None` → `resolve_bar_style` (:219-223) returns None.
- Builders ARE PUB (macro `impl_code_surface_builders!`, surface.rs:525 `pub fn scroll_bar(on)`, :532 `pub fn scroll_bar_styled(style)`, :460 `pub fn internal_scroll`, :436 `height`, :442 `max_height`) expanded onto CodeEditor (mod.rs:201) and CodeView (source.rs:141). One-liner fix path exists.
- Bar attaches at view.rs:676-687 (scroll-x) and wrap_scroll_content view.rs:769-772 (vertical vp) — BOTH only when viewport exists.
- **BIGGER GAP than lead recon**: view.rs:748-761 — vertical `scroll` viewport is built ONLY when `height` or `max_height` is Some; `(None, None)` → plain `body.min_h(...)`, NO viewport. Shell chain app.rs:10022-10060 sets neither (only `.grow(1.0).min_h(0.0)` on built El) → editor has NO internal vertical scroller at all → wheel dead, caret-follow dead, bar absent. `scroll-x` DOES exist (wrap(false) + internal_scroll default true, view.rs:682).
- Shell usage audit: CodeEditor::new exactly ONE site (app.rs:10022 editor_host). No CodeView::new in gitrune src/apps (diff side does not use kit CodeView).
- Kit tests prove: parity_and_layout_tests.rs:94-184 — internal_scroll(true)+height/max_height → keys "scroll"/"scroll-x" exist; outer-scroll pattern = app `col().scroll_xy()` + `internal_scroll(false)`.
- anchor.rs (pinned): `CodeLayoutHandle::scroll_to_anchor` pub (:591), `set_scroll_offset` pub (:566) — outer-viewport forwarding lane exists but is extra shell wiring.

## Candidate fixes (shell-side only)
A. `.max_height(<large>)` + `.scroll_bar(true)` on app.rs chain → kit owns wheel+caret-follow+bar; parent grow(1)/min_h(0) clamps actual height. [preferred if layout proves]
B. `.internal_scroll(false)` + shell `El::scroll(ScrollSpec)` wrapper + layout_handle forwarding → platform overlay bars (matches panels) but needs caret-follow wiring (scroll_to_anchor) — more code, more risk.

## Lane plan
- Phase-0/2: real-Runtime unit lane in gitrune apps/desktop lib tests (Runtime::new + key find "scroll"/"scroll-x", dump code-line-N, caret PgDn first-visible). Shell already has rt tests (app.rs:19038 area).
- Live A/B: %TEMP%\v5h24 fixture (≥200-line file), before.exe vs debug after, PNG right-edge column sample.
- NO crates/ edits. NO git writes. python/node edits only.

## Turn-1b findings (mechanics CONFIRMED)
- Runtime test API (rune-runtime/src/runtime/input/api.rs): `rt.wheel(x,y,dy)` (:157), `rt.key(KeyEvent)` (:303), `scroll_offset_f64(key)` (:248), `scroll_max_f64(key)` (:251), `scroll_at_bottom` (:242); `settle_all`/`presented` exist (frame.rs/elements.rs). Kit scroll-bar element key = "scroll-bar" (overlay: opacity 0 at rest, >0.9 after wheel — scroll_bar/visibility_tests).
- rune-edit HAS PageDown caret move (caret_motion.rs:577) — caret moves today but no viewport ⇒ no visual scroll today.
- Kit live tooling: rune `tooling` feature (enabled in apps/desktop Cargo.toml) parses `--script` with `{"type":"wheel","key":...,"dy":...}` + move/keys (tooling/parser_tests.rs). main.rs leaves --script/--snap/--tree to rune. LIVE wheel lane IS scriptable.
- FIX (shell-side, app.rs:10022 chain, before .build(k)):
  `.scroll_bar(true)` + `.max_height(EDITOR_SCROLL_CEILING)` — TWO lines needed: max_height creates the "scroll" viewport (wrap_scroll_content (None,None) early-return today), scroll_bar(true) paints the kit Kit-style bars on it (v+x). Use large finite ceiling (1e7) — flex shrink clamps vp to pane height; bar geometry follows vp rect.
- Scope: CodeEditor single site app.rs:10022. No CodeView users. Diff side = shell-own rows (not kit CodeEditor) — panels/diffs ride El::scroll(ScrollSpec) with platform overlay bars, unaffected.
- KEY PATHS: internal viewport key = "code-editor/scroll" (root key .key("code-editor")); bar = "scroll-bar" under it; h-bar key likely "scroll-bar-x" (scroll_bar/xy_tests).
- Test lane: mod tests_h24 in app.rs mirroring tests_h22 (THEME_LOCK, w3_repo, main_rs, open_editor, view, Runtime::new 1440x900). Long doc via rt.update( buffer.text = 240 lines ). Checks: vp exists+scroll_max_f64>0; wheel→offset grows + bar opacity>0.5; focus tap + rt.key PageDown→offset grows; bar element rect inside vp.
- Order: baseline cargo test --lib (573) [bg]; write tests → RED run (before-fix evidence); apply 2-line fix → GREEN; cargo check --all-targets; build debug; live A/B with --script wheel + --snap PNGs; docadd; results.json.

## Gate status
- NO crates/ edits (read-only recon OK). No git writes. Edits via node/python or edit tool only (src + docs only). Flush HANDOFF every turn.

## Turn-1e: ALL GATES + LIVE + ARTIFACTS DONE
- Unit: 5/5 GREEN (RED 5/5 recorded pre-fix); full `cargo test --lib` 578/0 twice (56.02s, 91.94s).
- check --all-targets 0e/0w; rustfmt temp-copy 57==baseline57 (0 mine); cargo build debug 11:37:18 → after.exe 141,580,800 B; before.exe untouched.
- Live A/B driver.py (%TEMP%\v5h24): dark-theme settings.toml seed + tree-row-1 open (row-0=repo collapsed; lesson: fixture tree row-1 is the file), --script wheel/PageDown arms + --tree + --snap; **11/11 PASS incl. L11 post-w0==pre-w0 byte-identical PNG (zero idle regression) and L12 pre-w1==pre-p1 (current release fully frozen)**; bar node live opacity 1.0 rect[1386,82,14,776] under wheel hold; pre side 0 bar nodes always; strip raw-ink lane abandoned (edge accent #3871e1 artifact, both sides) in favor of tree-opacity + idle-parity lanes.
- results.json 23 checks 0 FAIL (U-C1..5+U-RED, L0..L10+L11+L12, G-rustfmt/check/build/scope). docadd.txt written (Phase-0 table w/ file:line, fix scope, residual honesty incl. overlay-style bar + no page-jump determinism claim, user interim guidance: wheel dead TODAY, PgDn blind-typing TODAY, all fixed after swap). _manifest.json + pngs-manifest.json sha.
- Diffstat: apps/desktop/src/app.rs +210/−0, single file. Files for lead commit: src/app.rs only (+ docs/v5-evidence/hf24/* if lead archives: driver.py, checks.json, live-run.json, results.json, docadd.txt, trees/, pngs/, run/, _manifest.json, HANDOFF-h24.md).
- Own PIDs: 9852/21128 calib + 6 sweep arms; 20748 never touched (verified via Get-Process before/after).
- STATUS turn-end: COMPLETE. All artifacts flushed in %TEMP%\v5h24.

## Turn-1d: FIX APPLIED + tests GREEN (5/5)

- FIX (shell-side, app.rs editor_host chain ~:10022): `.max_height(EDITOR_SCROLL_CEILING)` + `.scroll_bar(true)` + const EDITOR_SCROLL_CEILING: f32 = 1.0e7 (:9958) with full cite comment. NO crates/ edits.
- Element path truth: kit wraps bar-attached vp in `scroll-scroll-area` → VP = "code-editor/scroll-scroll-area/scroll-scroll-area" WRONG → actual: `code-editor/scroll-scroll-area/scroll` (verified via lanes dump). Vertical bar: `.../scroll-scroll-area/scroll-bar` (+ /thumb, /press-strip, /thumb-slot); horizontal lane `.../scroll/body/scroll-x-scroll-area/scroll-bar` — el_of() scopes by path needle.
- tests_h24 (5, all GREEN): C-1 viewport mounted+clamped+extent(max_y>1000, scroll-x lane laid out); C-2 wheel→offset +300→ y>150, bar opacity>0.5 checked DURING hold (NOT after settle_all — overlay fades; 10×1/60 frames, settle runs fade-out); C-3 PgDn focus>40 + viewport follow y>100 (runtime caret-follow needs viewport ONLY — proves root cause); C-4 wheel-reveal (before>100 via Y not X — caught a (x,y) destructure bug) + thumb grip drag +144px→offset +804; C-5 short doc: vp exists, max_y≤1, editor-lane bars all invisible at rest (diagnostic Vec version — first version's loose needle matched another bar).
- RED evidence (pre-fix): all 5 failed at "code-editor/scroll must be a mounted scroll viewport" et al. — raw tail in this file; console 13.46s run.
- page-jump arm REMOVED from C-4: after drag release, presented() read of faded bar → press passed through/returned offset 0 (non-deterministic lane); thumb-drag + wheel + PgDn arms cover interactivity. Document as residual check via live PNG instead.
- Baseline re-run launched (expect 578/0). Next: rustfmt (temp-copy), cargo check --all-targets, cargo build debug, live A/B before.exe vs new debug exe (--script wheel keys + --snap PNG edge-column sampling, --tree), results.json ≥8 checks, docadd.txt.
- INTERIM-ANSWER FOR USER (verified in unit lanes): on the CURRENT release wheel is DEAD (no viewport ⇒ no wheel target), PgDn moves caret but viewport never follows, no bar, drag impossible. After fix: wheel + PgDn-follow + overlay bars + thumb drag ALL work (kit lane, no crates changes).



