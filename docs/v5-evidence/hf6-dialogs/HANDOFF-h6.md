# HANDOFF-h6 · Hotfix-6 (D-24 / D-72 / D-73) — living file (turn 5)

Repo: E:\AIProjects\gitrune · branch rune-v5 · HEAD 3bc452b (worker: NO git writes; only `git diff/status` reads)
Evidence: %TEMP%\v5h6 · demo: %TEMP%\v5demo\shop-h6 (NEW, seeded via git CLI) + origin-h6.git bare + wt-held-h6 worktree

## Done
- Baseline 484 green (baseline-test.log). BEFORE exe copied to %TEMP%\v5h6\gitrune-desktop-before.exe (2:06:41, HEAD 3bc452b, pre-edit).
- CODE COMPLETE for A/B/C:
  - A/D-24: conflict.rs new `pub fn escape` (confirm first, then dialog; dismiss parity: clears continue_when_resolved); app.rs on_key_capture Escape chain arm AFTER s.dialogs.escape() (~:6440). No search-field arm (card has no input - verified).
  - B/D-72: dialogs.rs Store.upstream_from_update + ask_reset_to_remote keeps update card; cancel_reset_to_remote shared by Cancel/scrim/Store::escape; run_reset_to_remote closes both on OK.
  - C/D-73: notify.rs builders short_remote_name / delete_remote_branch_message / delete_remote_branches_message / branch_held_worktree_message / delete_in_repos_message (verbatim). Store.delete_remote + delete_held cards (keys delete-remote-dialog/delremote-*, delete-held-dialog/delheld-*). app.rs: balloon ActionRun::DeleteTrackedBranch now OPENS the card (was: direct spawn); logview branch-menu Delete gated by ask_delete_held_branch (holding_worktree_of: non-main, branch matches, not containing project); OK -> begin_held_branch_delete -> worktree::spawn_remove(non-force) -> existing remove_inbox Err arm raises the W10 wt-force-dialog (verbatim "Remove it anyway...") -> force/remove OK success arms of worktree_poll chain app::delete_branch_lane (the logview arm lifted verbatim; Restore/View Commits/Delete Tracked Branch balloon preserved). force_cancel clears after_removed (cancel aborts chain).
- TESTS: 491 passed / 0 failed (test2.log) = 484 + 7 new: h6_escape_closes_confirm_before_the_dialog (conflict), h6_reset_upstream_cancel_returns_to_update_card, h6_delete_confirm_cards_gate_the_lanes, h6_holding_worktree_finder (dialogs), h6_begin_held_branch_delete_stores_the_chain, h6_force_cancel_aborts_the_held_delete (worktree), h6_delete_confirm_templates (notify).
- cargo check --all-targets 0 error / 0 warning (check2.log). cargo build debug exe mtime 2026-12-29 3:16:38 (build.log).
- Driver v2 written (hf6.py): A6 + B5 + C6 + D + S/HY groups (~40 checks).

## In progress / next
1. Run hf6.py fresh (fixed seeds: origin/main behind, pusher-only remote branch, dirty wt-held-h6/dirt.txt to force the #2 force card; secondary-click taps drive the REAL log branch-menu Delete route).
2. BEFORE script on gitrune-desktop-before.exe: (a) balloon DeleteTrackedBranch -> NO card + origin/pusher actually deleted (the honest no-confirm proof); (b) Esc on conflicts card today keeps it open (d-24 before); (c) reset-up cancel closes BOTH (d-72 before).
3. hf5/hf4 suite reuse into %TEMP%\v5h6 (33 + 35 checks) - fresh dirs.
4. Docs: v5-log.md hf6 section + acceptance 5.4 NOTE lines + docs/v5-evidence/hf6-dialogs (results.json, run log, hf6.py, before.py, <=3 png, lead-verify stub note).
5. FINAL REPORT: root causes, before/after file:line, diffstat (git diff --stat, read-only), cargo tails, evidence table, file list for lead commit.

## Key facts (verified)
- rune script protocol: {"type":"tap","button":"secondary","key":...} works (rune-devtools tooling/script.rs:276-307; secondary down+up at the element center) -> real-menu route available.
- logview branch pane rows: log-branch-row-{i} (i includes group nodes!) -> locate by label substring (branch_a11y: "branch topic" style) in the probe tree; menu opens on_secondary_press:226-232 -> keys log-branch-menu-delete.
- notifications history actions: notif-entry-<id>-action-<i>; load_history forces balloon=false, actions kept verbatim -> pre-seed notifications.json in the recents dir works. DeletedBranch JSON is camelCase {name,tip,upstream,unmerged}.
- cf-merge closes the conflicts dialog and opens the editor tab; while the confirm is up the conflicts card is NOT mounted (dialog flag false) - A4 asserts merge-host + merge-confirm-dialog instead; conflicts survives reopening (A3).
- git window tab strip: git-tab-log switches the Log tab; commit banner link key commit-opbanner-vcs-resolve-conflicts (kp=commit).
- B2 z-order: dialogs.rs overlay pushes update-dialog first, reset-upstream-dialog later (later = on top); tree dump order proves stacking.

## Risks
- If secondary tap fails on treeitem (press_point routing), fallback: dispatch-level route via pre-armed Store through a tiny harness action? NOT allowed to add product surface for evidence; then fall back to model-level C2 evidence + unit pins (already 7 tests) + BEFORE/AFTER exe diff.
- D chain waits: 3 spawned git jobs; generous waits (2.5-8s per hop).

## Status line (turn 5): impl+491 tests+gates DONE; driver v2 next run.

## Status line (turn 6)
- Driver v3 (hf6.py) complete: S0/S1 + A1-A8 (16 checks) + B1-B6 (11) + C2-C6 (10) + D1-D6+D5r (11) + E1 (1) + HY (2) = ~51 checks.
- BEFORE script (hf6-before.py) on the copied old exe: 4 deviation proofs + HY (6 checks); own clone shop-h6b/origin-h6b.
- Fixes: BASE sha in seed (message "base" was not a ref); reseed_held between D5/D6; e1 stray tap removed.
- RUNNING: python hf6.py -> run-main.log (job). Next: BEFORE run, hf5/hf4 reuse, docs, final report.

## Status line (turn 7) — finisher hf6b AUDIT + TRIAGE + GREEN
- Audit: `cargo test --lib -j 2` **491 passed / 0 failed** (audit-test.log, 36.10s) — re-confirmed on the working tree; exe mtime 3:16:38 == build.log (no rebuild). NO product bug found in the 6 modified src files (they passed 491 + the whole gauntlet untouched).
- Triage of the 23 FAILs = ALL harness targeting, ZERO product fixes:
  1. `commit-opbanner-vcs-resolve-conflicts` (stale in HANDOFF §Key facts) → REAL key `local-opbanner-vcs-resolveConflicts` (kp=local on the Git window's default Local Changes tab, commit.rs:3218; only dots->dashes, camelCase kept, conflict.rs:1828) — killed A1-A8+A4/A5/A6+A3+E1 (rc=2).
  2. script `"ctrl": true` ≠ app chord: app.rs:6593 `ev.is_command('t')` reads Mods::cmd; rune key_table.rs:332-343 — ctrl:true is PHYSICAL ctrl only → every Ctrl+T step no-op'd (B1, then b2/b3/b4 cascade) — fixed to `"cmd": true`.
  3. A4's premise rewritten to the truth: cf-merge closes the conflicts card; the stack proof = conflicts-dialog THEN cmd+T update-dialog (probe Q1) → order assert via layer position.
  4. bare `{"t":..,"wait_s":..}` steps are pointer taps at a stale position (v3 b1 step 2) → removed/move-based.
  5. radio `checked` lives ONLY in the nested a11y states (elements dump has none) → `states()` helper (B3).
- v4 run: 58/60; two RESIDUAL FAILs triaged as harness drift, fixed honestly (not by weakening): B3 baseline "ahead by 1" conflated seed vs A-group state → pre/post snapshot equality (2==2 PASS); D6 balloon assert dumped at t=27 but info balloons fade at 10s → at=21 + (balloon live OR persisted notifications.json title) dual-source.
- **MAIN run v4b = 60 checks / 0 FAIL** (run-main-v4b.log). **BEFORE run = 7/7 PASS** (run-before.log, gitrune-desktop-before.exe 2:06:41): (a) Esc kept the conflicts card open; (b) Cancel closed BOTH cards; (c) balloon Delete ran with NO card and origin/beforeme really vanished from the bare origin; (d) held delete = no card, raw lane, branch survived.
- Before-driver bug fixed in harness only: `commit -aqm` can't stage the untracked local-only.md (seed assert) → add+commit.
- IN PROGRESS: hf5 (33) + hf4 (35) reuse on the new exe -> run-reg5.log/run-reg4.log; then docs/v5-log hf6 section + acceptance NOTE lines + archive docs/v5-evidence/hf6-dialogs/.

## Status line (turn 8) — hf6b DONE: everything green, evidence+docs+archive shipped
- AUDIT: cargo test --lib -j 2 = **491 passed / 0 failed** re-run (audit-test.log, 36.10s); exe mtime **03:16:38 == build.log** (no rebuild); check2.log real cargo lines 0 error / 0 warning; src files NOT touched by finisher (git diff --stat identical to worker: 6 files +566/-40). No product bug found.
- MAIN: hf6.py v4b **60 checks / 0 FAIL** (run-main-v4b.log, results.json exe_mtime 03:16:38). v3's 23 FAILs triaged to three harness root causes (see turn 7) + two fragile asserts fixed by tightening (B3 pre/post snapshot; D6 balloon window 10s fade -> at=21 + persisted-history fallback). Zero product-surface changes for evidence.
- BEFORE: hf6-before.py on gitrune-desktop-before.exe (02:06:41) **7/7 PASS** (run-before.log, results-before.json): Esc kept the conflicts card; Cancel killed BOTH cards; balloon Delete ran with NO card and origin/beforeme really deleted from bare origin; held-branch Delete = no card, branch survived. (Harness bug in its own seed: `commit -aqm` never stages untracked local-only.md -> add+commit.)
- REGRESSIONS (fresh, HF5_EXE/HF4_EXE = 03:16:38 exe): hf5 **33/33** (run-reg5.log + reg5-results.json), hf4 **35/35** (run-reg4.log + reg4-results.json).
- DOCS: v5-log.md section `## Hotfix 2026-12-29-6 · 对话框三笔偏差清账（D-24/D-72/D-73）` appended (starts line 389; 现象/参照依据/修复 per item with file:line/取证表 before↔after/纪律/接管账/交付/lead-verify; ends with empty `- 架构师独立复验：`); acceptance §5.4 NOTE lines inserted at :268-269 (闭合于本单…待架构师复验); evidence README: hf6 row + shot index + survivors `v5h6` (all python-utf8, LF, no BOM, FFFD=0).
- ARCHIVE: docs/v5-evidence/hf6-dialogs/ = results.json, results-before.json, reg5/reg4-results.json, run-main-v4b.log, run-before.log, run-reg5/reg4.log, hf6.py, hf6-before.py, HANDOFF-h6.md, c3-card.png / b2-confirm.png / d3-held.png (15 files). .log NOT ignored (check-ignore shows the `!docs/v5-evidence/**` exception winning).
- PROVENES (finisher, %TEMP%\v5h6): hf6-probe.py / hf6-probe2.py / hf6-probe3.py + probe1/2/3.log — the key/schema discoveries behind v4 (banner key, cmd vs ctrl, a11y states, log row labels, held-card route). Kept out of the archive except via the log prose (they are re-derivable).
- Lead commit list: apps/desktop/src/{app,conflict,dialogs,logview,notify,worktree}.rs + docs/v5-log.md + docs/v5-acceptance.md + docs/v5-evidence/README.md + docs/v5-evidence/hf6-dialogs/**. No .gitignore change needed.


