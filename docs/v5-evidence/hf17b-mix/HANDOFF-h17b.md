# HANDOFF-h17b (FINAL) — S-1 wave part 2: rgba()/color-mix parse + scrim polarity + sRGB mix repair

## Status line (final, 18:0x)
- ALL GATES GREEN. Ready for lead commit.
- Repo state for commit: ` M apps/desktop/src/theme.rs` (+348/−14) + ` M apps/desktop/src/app.rs`
  (+11/−6) — 2 files, +359/−20; tree otherwise clean, zero strays (this HANDOFF lives here, in
  %TEMP%, per lead patrol correction).

## FIRST ACTION (pre-edit, done)
- before.exe (sha 5BC800DF…, mtime 13:51:36) = canonical E:\rust-target\debug\gitrune-desktop.exe
  @ 9dad717 post-17a; snapshot.txt + exe-info.txt.

## Gates (raw tails archived in this dir)
- cargo test --lib -j 2: **551 passed / 0 failed** (546 baseline + 5 h17b; cargo-test-lib-final.txt;
  re-run byte-verified after the fmt-incident recovery: 551/0 again).
- cargo check --all-targets -j 2: exit 0, **0e/0w**.
- build debug: mtime 17:03:20, size 141,474,816, sha EF0A718389EDBDC63C42CA5EC08DAE2FD3F19DC54077098FEF5EBCC364FD7A85; copied to after.exe (identity re-verified last turn).
- fmt parity (rustfmt --config-path <root rustfmt.toml> --check on byte-copies): theme mine 0 ==
  HEAD 0; app mine 29 == HEAD 29 with pairwise byte-identical hunk content → zero drift added.
  Final files: theme.rs 53,127 B (CRLF preserved), app.rs 842,122 B (LF preserved, byte-identical
  to the pre-incident verified copy).

## Evidence
- live/results.json **16/0** (scrim dumps both modes + PNG darkening both modes; tint dumps×4 +
  PNG×2; submit rest control + hover #6888e2→#4f81e2; overlay controls stable ×2).
- h16live/results.json **20/0** (identity; tint expectations honestly repriced to 17b bytes).
- stateaudit-results.json **16/0** (new scrim_black_veil_17b; f_light hover pixel pre/post
  #f7f7f7 byte-identical — overlay immunity re-proved against before.exe).
- census.json machine census; docadd.txt section (cite table + mix-site census + STATE #11 closed
  + empty - 架构师独立复验： line).

## Incidents (honest)
- `cargo fmt -p … -- --check <files>` mis-handled positional paths and entered WRITE mode,
  duplicating theme.rs ~64× mid-verification (app.rs byte-rewritten content-identical). Recovered
  from verified copies (fmtbase/app_mine.rs + theme_cur.rs) via node rebuild + 7-hunk fmt fix;
  EVERY gate re-run after recovery (test 551/0, check 0e/0w, build, fmt parity, all live lanes
  flew on the recovered build). Rule recorded: standalone rustfmt --check on temp copies only.
- v1 flights: argv splice broke --at (rc=2) and the welcome gear-menu needs real popup mechanics
  (script tap on the trigger didn't expand in-scene) → v2 uses the New Branch dialog
  (log-tool-new-branch) for the scrim lane — full-window k.c.scrim element, both palettes.
- PID hygiene: all launched flight PIDs awaited to exit; final process list = user 4632 +
  preexisting 5848 only; 4632 never targeted by any kill.
