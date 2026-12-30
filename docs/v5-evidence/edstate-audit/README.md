# EDSTATE evidence archive (editor / diff / console text-state colors)

HEAD audited: `78d5ddb` (rune-v5). Ledger: `EDDIT.md` + `eddit.json` (34 rows).
Oracle raw lines: `oracle-cites-raw.txt`. This dir is UNTRACKED — the lead stages at commit.

## Contents
- `EDDIT.md` — totals, method, ranked defects (14 rows), fixes (3), gates, triage ledger.
- `eddit.json` — machine rows (per-lane spec dark/light + cites + shell file:line + pre/post measured).
- `oracle-cites-raw.txt` — every cite printed verbatim (tokens.css / cm theme+highlight / cm.ts /
  DiffEditor+GitLog+LogPane css / global.css ::selection / shell anchors / kit code_editor+selection).
- `drivers/` — the live取证 drivers:
  - `es1.py`  editor lanes light+dark (e1a/e1b caret-blink pair, e2 active sel, e3 blur sel,
    e4 gutter drag, e5 find, e7/e8 dark)
  - `es2.py`  diff split + console (d1/d2 shop-h7 eoltarget, d3/d4 console light/dark)
  - `es3.py`  es-demo batch (f1-f9: caret blink, active/inactive sel, dark sel, unified+split diff
    with word pills, find bar)  — needs the `es-demo` scratch repo (see Reproduce)
  - `es4.py`  post-fix re-capture of the same chains (p_f3/p_f4/p_f5/p_f6)
  - `es5.py`  dark split diff (d5), console err (d6), find bars (d7/d7b)
  - `pe8.py`  dark caret post-fix pixel probe
  - `pixels.py`  PNG mode/scanline digest helper; `digest.py`  dump reader helpers;
    `mkcites.py`/`mkjson.py`  artifact generators; `apply_tests.py`  the tests_eddit module applier
- `dumps/` — representative RAW evidence (kept small deliberately): 12 `--tree` JSONs + 11 PNGs
  covering every lane both palettes, pre- and post-fix. Full run dir stays in `%TEMP%\vedit\`
  (26 dumps + 26 PNGs, 13.7 MB — archived here as digest per the >300 KB rule; regenerate with the
  drivers against `%TEMP%\vedit`).
- `test-run3.log` — the 566/0 gate tail (apps/desktop workspace).
- `before.exe` — 135 MB snapshot of the pre-fix exe (NOT copied into the evidence dir; lives in
  `%TEMP%\vedit\before.exe` for A/B; deletable after lead review).

## Reproduce
```
set CARGO_TARGET_DIR=E:\rust-target
cd E:\AIProjects\gitrune\apps\desktop && cargo test --lib -j 2          # 566/0
:: scratch demo (es-demo) creator is in the transcript; or use shop-h7 chains from es1/es2
python drivers\es3.py && python drivers\es4.py                          # pre/post need the right exe
```
Pixel reads are byte-space post-hf17a (no gamma compensation needed; see EDDIT.md header note).

## LOSS REGISTER
No losses: every scenario produced its dump+PNG at rc=0. Two known harness caveats:
`--evidence-action vcs.pull` opens a DIALOG (no console line), and console err/info lines land from a
spawned thread that can finish after `--at` (pinned via source + w9 unit instead — honest gap in EDDIT).
