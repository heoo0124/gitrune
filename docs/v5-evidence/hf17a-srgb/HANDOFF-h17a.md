# HANDOFF-h17a (living) — S-1 decode-on-entry, PLAN COMMIT-1 scope

## Status line (updated every turn)
- Turn ~12: code + unit gates DONE. A/B live + suite reruns IN PROGRESS.

## Done
- Repo verified: `E:\AIProjects\gitrune` @ rune-v5, HEAD **a49e6bf**, clean tree; baseline
  `cargo test --lib -j 2` = **542 passed / 0 failed** (cargo-test-lib-baseline.txt).
- FIRST ACTION: pre-fix exe snapshot `%TEMP%\v5h17a\before.exe` from the canonical
  E:\rust-target\debug\gitrune-desktop.exe (mtime 2026-12-30 12:22:44, sha256
  B9B716D84ED1C36060CE80E2007EC3784EBE00F19E26A69642B8641B36F65085) — copied BEFORE any edit.
- Edits (diff = theme.rs core + doc, logview.rs closure, github.rs helpers, 4 new tests):
  1. theme.rs:150 `parse_hex` -> `rune::hex(v)` (+STATE row #1 closed doc, no D-declaration —
     parity fix, cites rune-core color.rs:6-12/:329-336).
  2. theme.rs `hex_of` -> `lookup(name).hex()[..7]` (+read-side twin doc; keeps
     hex_of("accent")=="#3871e1" so the settings radio match app.rs:603/5685 survives).
  3. theme.rs:566 test `eq` closure -> encode-first (`rune::color::srgb_encode`); 9 octet pins
     verbatim. `c.a` comparisons untouched (alpha never decoded).
  4. logview.rs:2804 test `hex` closure -> `c.hex()[1..7]` (no '#', matches the bare pins);
     3 lane-palette pins verbatim.
  5. github.rs:3205 `rgba()` -> `Color::srgb_u8`; gh_color -> `rune::hex` first with the old
     2-digit-fallback grey arm preserved. Trivial via existing helpers (plan "fix-free" sites).
  6. r-3 NOTE appended to the hf16 submit_hover comment (mix operands now linear; mix_srgb
     repair = hf17b, plan §4.3/R-3).
  7. NEW tests (theme::tests): s1_hex_of_reads_back_every_authored_hex (roundtrip, BOTH modes,
     #rrggbbaa-exact, last-declaration-wins filter), s1_known_pairs_are_the_spec_colors
     (#c42b1c/#b3271a/#2a4371/#3871e1 + raw/255 negative pin + hex_of lane),
     s1_overlay_lanes_are_gamma_invariant (8 dark + 9 light pure-white/black overlays byte-pinned),
     s1_parse_hex_rejects_garbage_rune_style (strictness upside + short forms).
- Gates: `cargo check --all-targets` **0e/0w** (cargo-check-all-targets.txt);
  `cargo test --lib -j 2` = **546 passed / 0 failed** (cargo-test-lib-final.txt) = 542 baseline + 4.
  **ZERO hex literals repinned anywhere** — the plan's enc(decode(v))==v claim HOLDS in this run
  (542 old tests green with only the 2 one-line closure edits).
- fmt: baseline parity. Repo at HEAD is NOT `cargo fmt --check`-clean under apps/desktop
  (15 pre-existing files incl. logview.rs:564 — apps/desktop is its own workspace; the root
  120-col rustfmt.toml never applied; hf16 landed the same). My edited sites are fmt-clean;
  the only diff in my files (logview:564) reproduces verbatim at stashed HEAD.
- Post-fix debug exe: mtime 2026-12-30 13:51:36, size 141,464,064, sha256
  5BC800DF33B665227E20FDB8313635C360DE8A2BC8786B5028CFD304C94D17E0 (build-debug.txt).
- INCIDENT (self-own): a `$(...)` typo in the build job launched the freshly built exe once
  (pid 2864, my own child, no repo dir) — killed it; never pid 13004 (user window).

## Pending
- LIVE A/B: run before.exe vs post-fix exe over the §3.4 scenario set ->
  `%TEMP%\v5h17a\results.json` (>=10 checks, 0 FAIL, before/after hex table).
- shift()->identity reruns (fresh copies under %TEMP%\v5h17a\, archived drivers UNTOUCHED):
  state-audit pixels/digest + hf16 h16results -> expect PASS.
- Collateral spot: journey_j2 / reg geometry (green expected).
- docadd.txt section + final report to lead.
