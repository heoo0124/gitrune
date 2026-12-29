# HANDOFF h13 · diff geometry bundle (divider 30 / toolbar 40 / row pitch 22) — DONE
Repo E:\AIProjects\gitrune @ rune-v5. Baseline HEAD 76a73d9 (metrics audit, 519 lib green).
NO git writes from this agent (lead commits). Evidence: docs/v5-evidence/hf13-diff-geom/.

## Status (all gates closed)
- [x] AUDIT.md read; scope = defects #2 #3 #8 (rows 2/3/8)
- [x] Audit commit LANDED (76a73d9) before app.rs edits -> no index race; zero git writes
- [x] #2 divider: view renders diff_divider_cell (w=diff::DIVIDER_W 30, bg-app, 1px border L/R;
      kit border is paint-only (paint.rs:340-343) + global.css:14 border-box -> outer 30 exact)
      between halves of every split code row (-r{i}-div) AND through the fold band
      (-gap-{n}-L/-div/-R, x-continuous)
- [x] #3 TOOL_H 30->40 (--h-header tokens.css:259 / DiffEditor.module.css:13); 24px buttons
      centered, inset 8 pinned
- [x] #8 RULING: ROW_H 17->22 (--lh-code tokens.css:251 via cm.ts:326). 17 never declared
      (D-1..D-82 empty) => parity, NOT D-83. Fold math line-count based (COLLAPSE_*/EXPAND_STEP),
      scroll is key-based, page_rows is tree ROW_H=24 => zero repin needed; GAP_H 22 kept
- [x] mod tests_hf13: 5 tests, 26 asserts, real-Runtime presented() lane
- [x] cargo test --lib 524 / 0 (519 + 5)
- [x] cargo check --all-targets 0e/0w
- [x] cargo build debug mtime 2026-12-30 03:48:10 (141,463,552 B)
- [x] live dumps: h13.py shop-h7 (vm1 r3 chain) 15/15; h13b.py seeded repo-h13 fold/expand
      7/7 (gutter 30 through band, x continuous 828, 34->tap->14 lines + 20 divider rows)
- [x] regression: hf7 driver copy (OUT->reg-hf7, HF7_EXE=03:48 exe) 46 checks 0 FAIL
- [x] fmt NOTE: HEAD not rustfmt-clean (app.rs 22 pre-existing hunks); my additions 0 new hunks
- [x] docadd.txt final in %TEMP%\v5h13 + archived; lead merges into docs/v5-log.md

## Files delivered (for lead commit)
- apps/desktop/src/app.rs   : diff_metrics ROW_H 22 / TOOL_H 40 + ruling cites; split loop inserts
                              diff_divider_cell; diff_gap_row(+split param, halves -L/-R, band key
                              kept on outer row); diff_divider_cell new fn; w6_repo/w6_display
                              pub(crate); mod tests_hf13 (5 tests)
- apps/desktop/src/diff.rs  : DIVIDER_W doc-comment ONLY (model behaviour unchanged)
- docs/v5-evidence/hf13-diff-geom/** : drivers, results.json 15/15, resultsb.json 7/7,
  reg-hf7.log 46/0 + reg-hf7 trees/pngs, cargo tails, build log, 4 diff tree.json, docadd copy
- docs/v5-log.md            : docadd section (LEAD merges)

## Notes for lead
- Retained-tree lesson: diff_opts.mode flips do NOT dirty the Runtime tree when poked between
  frames (hf13 debug run) -> hf13_probe sets mode BEFORE Runtime::new; documented in test comment.
- New dump keys exist only in new tests/evidence: -r{i}-div, -gap-{n}-div/-L/-R, -gap-{n}-band
  (unified clickable sub-band; outer -gap-{n} kept for existing key-lane compatibility).
