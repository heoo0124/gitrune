# HANDOFF-h9 — release build: async jobs never wake the UI (Log tab stuck on "Loading…")

Repo `E:\AIProjects\gitrune` @ `rune-v5` HEAD d020d54. Agent: hf9-release-stall. 16:17 → 19:1x. **DELIVERED — ALL CHECKS GREEN.**

## Verdict
1. **Hypothesis CONFIRMED as the product bug** (mechanism refined): rune windows at rest draw
   zero frames; the shell's ONLY armed wake was `notice_next_due` (fades/status/task/≤60 s
   clock-minute) — nothing was ever armed for `git_pending` / inboxes. Workers only write
   `Mutex<Option<_>>` (no Tx off-thread). A job completing after the last input/animation frame +
   armed deadline is never adopted → eternal Loading until next mouse/key or the minute tick.
   Live-window proof (release exes, zero scripted input, adoption marker = `git-log-session.json`
   written only by `log_persist` on poll-adoption):
   * OLD exe deep-h8 idle: adopt **60.18 s** (minute-tick rescue) — 2nd run 60.25 s
   * OLD exe one pointer event @12 s: adopt **12.03 s** — wake-on-event, the P1 itself
   * NEW exe idle: **0.93 s** (deep-h8) / 0.67 s (shop) / 0.89 s (real repo, d020d54 blob)
   * at-rest CPU NEW exe 10 s after drain: **0.0 %** (wake cancelled, zero frames restored)
2. **Lead's debug-vs-release harness split was a red herring** (declared): `--script/--at` steps a
   VIRTUAL clock (1/fps per loop iter); release frames cost ~0.03-0.2 ms wall, so `--at 30` at
   60 fps ≈ 0.5-1.2 s wall — the 0.6-2 s queries simply had not finished. Old exe DOES load in
   the harness at `--at 120` (rows@virtual 61 ≈ wall 0.64 s), `--fps 240` (rows@virtual 10),
   `--realtime` (all normal). Debug's ~10× slower frames buy the wall time. So "debug ok /
   release stalls" in the harness = wall-clock starvation, NOT (only) the wake bug; the wake bug
   is proven above on live windows. R13 (old==new, both 0 rows at strict 60fps at=17) records it.
3. User's 13:54 screenshot (pre-hf5 release) showing rows: consistent — that build's window had
   pointer activity after completion; can't date the regression further (all prior evidence ran
   on debug; declared honestly in v5-log).

## Fix (apps/desktop/** only; crates/ untouched)
* app.rs: `async_work_pending` (git_pending>0 || clone.busy — counter decremented AFTER inbox
  publish, so 0 proves adoptable), pure `job_wake_delay_at` backoff ladder (50 ms → 1 s @>2 min
  → 5 s @>10 min; a panic-stuck counter can never pin 20 wakes/s forever, and the floor stays
  ≤ the minute-tick the app already paid), `arm_job_wake` (stamps `job_next_due`, resets
  `job_wake_since` when the run ends), `arm_wakes(s,tx)` = notice `wake_at` + keyed lane
  (`Tx::wake_at_key(JOB_WAKE_KEY,…)` / `Tx::cancel_wake`, rune's lazy-WakeAt coalescing lane).
  Fields `job_next_due` / `job_wake_since`.
* main.rs: poll closure calls `app::arm_wakes(s, tx)` (replaces the bare `wake_at` block).
* Tests +7 → **509 passed / 0 failed** (`cargo test --lib`, cargo-test-final2.txt), incl.
  `hf9_runtime_arms_a_wake_while_a_job_is_pending` driving the REAL `rune::Runtime` through the
  same `arm_wakes`: pending → `wake_deadline() Some(≤0.12s)`; drained → `None`.

## Gates
* `cargo test --jobs 2 --lib` 509/0 (E:\rust-target)
* `cargo check --jobs 2 --all-targets` 0 error / 0 warning Finished
* clippy `-D warnings`: 15 errors ALL pre-existing (app.rs:245/399/420/775/776/1051/1282/1289/
  1521/1635/1884/1897, stash.rs:1442/1444, worktree.rs:1502) — zero in hf9 code (line-checked)
* **release exe E:\rust-target\release\gitrune-desktop.exe 19:02:44; debug 19:03:13** (final tree;
  re-verified on them: wake-new-deep-G adopt 2.07 s, cpu-new-G at-rest 0.0 %)
* canonical 16:05 image → `gitrune-desktop.1605.exe` (rename-to-make-room; user window 14568
  untouched, still running its old image; also kept as old-exe control `gitrune-old.exe`)


## Evidence (all on RELEASE exes; %TEMP%\v5h9 → docs/v5-evidence/hf9-release-wake/)
results.json = **18 checks / 0 FAIL** (13 harness R1-R14 + 5 live W1-W4/C1), wake-*.wake.json +
cpu-*.cpu.json raw, h9-suite-final.log, cargo logs, h9{suite,wake,real,cpu,probe,time,results}.py,
2 png (old stall / new loaded). Total ~458 KB.

## Files for lead commit
apps/desktop/src/app.rs (+265), apps/desktop/src/main.rs (+7/−3), HANDOFF-h9.md,
docs/v5-log.md (§Hotfix 2026-12-29-9 + 架构师独立复验 empty tail line), docs/v5-lessons.md
(§4-15 discipline line), docs/v5-acceptance.md (§5.4-adjacent hotfix-9 NOTE),
docs/v5-evidence/README.md (hf9 row), docs/v5-evidence/hf9-release-wake/**.
No git writes performed; edits via edit/python-utf8 only.
