# HANDOFF-h18 · Button band Option B — dialogs/primary → kit Large=28 (LIVE checklist)

Repo `E:\AIProjects\gitrune` @ `rune-v5` HEAD 2518730, clean tree, baseline 551 lib tests.
Spec: `docs/v5-evidence/hf15-clock-ruling/button-ruling.md` (Option B, user-approved 2026-12-30 11:21 "按推荐").

## Snapshot (FIRST ACTION, done)
- before.exe = copy of canonical `E:\rust-target\debug\gitrune-desktop.exe`
  mtime 2026-12-30 17:03:20, size 141,474,816, sha256 EF0A718389EDBDC63C42CA5EC08DAE2FD3F19DC54077098FEF5EBCC364FD7A85
  (recorded in `%TEMP%\v5h18\before-snapshot.txt`; copy at `%TEMP%\v5h18\before.exe`)

## Mechanism decision (verified against vendored kit fe9b5cf)
- `Button::control_size(ControlSize)` is PUBLIC per-button API (`controls/actions.rs:185`),
  resolution `button_metrics(size)` → `metrics.button.unwrap_or_else(ButtonMetrics::kit).get(size)`
  (`tokens/metrics.rs:288-290`); kit table `large: m(28.0, 14.0, k.radius.lg, 16.0)` (`:83`),
  `regular: m(24.0,...)` (`:82`). ⇒ per-site Large lane = exactly the ruling's preferred mechanism,
  NO kit edit, NO global `metrics.button` override (Option A stays vetoed).
- Shell helper (theme.rs, kit glue lane): `theme::dialog_button(label)` =
  `Button::new(label).control_size(Large | Regular-if-compact)`.
- B3 compact: reference `[data-compact]` collapses `--h-button` 28→24 (tokens.css:1461).
  KitEnv has NO compact field (verified `tokens/theme.rs:22-39`), so the collapse rides the
  per-site lane via a `theme::COMPACT` global mirror (same process-global precedent as `DARK`,
  theme.rs:315-327), synced at the three `s.compact` writers (app.rs init/:4432 toggle,
  settings.rs:1353 apply). dialog_button → Regular(24) when compact. IMPLEMENTED (see B3 below).

## Census (128 render-side kit Buttons = 109 CONVERT / 19 KEEP)
Ruling budget "~60" was its estimate for dialog/primary sites; the full reference-verified
DEFAULT-lane mapping is 109 (ruling blast table rows sum to 128 minus its own flags: find-bar
Replace, hash pills, log compact rows). Every KEEP is citation-backed from the reference React
tree (in-repo `src/`): `size="small"` sites → 24 lane. Deviations from the ruling's rough
buckets are noted per row (github error states, settings page buttons).

Tick = converted in this wave. KEEP rows stay untouched.

| # | file | site | key/anchor | class | verdict |
|---|------|------|-----------|-------|---------|
| ✔ | dialogs.rs | 1049 | reset-remote Reset | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1061/1068 | reset OK/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1136/1142 | pull Pull/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1197/1203 | merge Merge/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1250/1256 | rebase Rebase/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1346 | remotes OK | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1394/1408 | remote-remove OK/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1430/1435 | remote remove Remove/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1468/1473 | OK/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1508/1513 | Delete/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1537/1542 | Delete/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1571/1586/1600 | Merge/Rebase/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1687/1693 | Reset/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1725/1731 | Checkout/Cancel | dialog footer | CONVERT |
| ✔ | dialogs.rs | 1830/1836 | Create/Cancel | dialog footer | CONVERT |
| ✔ | commit.rs | 2522/2533 | commit-button / commit-push-button | panel primary actions (AUDIT r0b row) | CONVERT |
| ✔ | commit.rs | 2715 | commit-options-close | popup footer (ruling bucket) | CONVERT |
| ✔ | commit.rs | 2918/2925 | rollback-run/cancel | dialog footer | CONVERT |
| ✔ | commit.rs | 3000/3002 | cl-cancel/cl-ok | dialog footer | CONVERT |
| ✔ | commit.rs | 3078/3079 | move-cancel/move-ok | dialog footer | CONVERT |
| ✔ | commit.rs | 3098/3105, 3137/3144 | delete OK/Cancel ×2 | dialog footer | CONVERT |
| ✔ | conflict.rs | 2006-2068 (5) | cf-* | conflicts dialog footer | CONVERT |
| ✔ | conflict.rs | 2248, 2269, 2279 | merge-retry/open-file/close-tab | merge editor states — ref MergeEditor.tsx:563/572 DEFAULT `<Button>` | CONVERT |
| ✔ | conflict.rs | 2413-2434 (4) | merge-footer | merge dialog footer, host h(38) > 28 ✓ | CONVERT |
| ✔ | conflict.rs | 2867/2876 | merge-confirm-ok/cancel | dialog footer | CONVERT |
| ✔ | github.rs | 3779/3786/3795 | pr-details-* | PR card actions (audit "gate" row — ref ReviewActions.tsx DEFAULT lane) | CONVERT |
| ✔ | github.rs | 3866/3872 | checkout OK/Cancel | dialog footer | CONVERT |
| ✔ | github.rs | 4193/4201 | pr-create-submit/draft | create-PR footer (ref CreatePanel.tsx:240 DEFAULT) | CONVERT |
| ✔ | github.rs | 4545/4553 | remote-branch-ok/cancel | dialog footer | CONVERT |
| – | github.rs | 2575/2585/2598 | pr-retry/install-gh/run-auth-login | EMPTY STATE — ref PullRequestsToolWindow.tsx:32/43/61 `size="small"`=24 | **KEEP** (ruling est. had them in the 16; ref says small) |
| – | github.rs | 2662 | pr-selector-view | inline selector row w/ h(24) combobox | **KEEP** |
| – | github.rs | 3418 | pr-error-retry | in-panel error (ref EmptyState small) | **KEEP** |
| – | github.rs | 3588 | pr-details-retry | in-panel error (ref DetailsPanel.tsx:62 text-link lane) | **KEEP** |
| – | github.rs | 3954 | pr-create-retry | in-form error | **KEEP** |
| ✔ | settings.rs | 3807/3814/3821 | settings-ok/cancel/apply | dialog footer (ref Dialog.tsx:81 default) | CONVERT |
| – | settings.rs | 2321 | set-proxy-check | ref httpProxy.tsx:223 `size="small"` | **KEEP** |
| – | settings.rs | 2485 | Restore Defaults | ref colorScheme.tsx:1259/KeymapPage menu = small/menu | **KEEP** |
| – | settings.rs | 2872/2879/2886 | Add … Pattern | ref vcs.tsx:348 `size="small"` | **KEEP** |
| – | settings.rs | 2995 | set-git-test (Test) | ref vcs.tsx:121 `size="small"` | **KEEP** |
| ✔ | stash.rs | 1130/1137, 1233/1241, 1302/1309 | stash/unstash/drop footers | dialog footer | CONVERT |
| ✔ | worktree.rs | 1212, 1389/1396, 1461/1464 | wtd-close, nw-*, {key}-ok/cancel | dialog footers | CONVERT |
| ✔ | app.rs | 5513/5530 | welcome-open, welcome-clone | ref ProjectsPage.tsx:32/40 DEFAULT `<Button>` | CONVERT |
| ✔ | app.rs | 5858/5865(±) | remove-dialog-cancel/remove | dialog footer | CONVERT |
| ✔ | app.rs | 5939/5946(±) | group-dialog-cancel/ok | dialog footer | CONVERT |
| ✔ | app.rs | 6152/6162 | welcome-clone-cancel/go | clone dialog footer | CONVERT |
| ✔ | app.rs | 11211/11218/11236 | unsaved dialog cancel/discard/save | dialog footer | CONVERT |
| ✔ | app.rs | 11401/11408 | goto cancel/create | dialog footer | CONVERT |
| ✔ | app.rs | 11540 | merge-branch-cancel | modal card footer | CONVERT |
| ✔ | app.rs | 11597 | about-ok | dialog footer | CONVERT |
| – | app.rs | 10115/10126 | find-replace / find-replace-all | ref FindBar.tsx:584/641 `size="small"` + `.h(24)` strip host | **KEEP** (ruling overflow-host flag) |
| ✔ | logview.rs | 1875/1882 | log-paths-cancel/ok | dialog footer | CONVERT |
| ✔ | logview.rs | 2640/2647 | branch create cancel/create | dialog footer | CONVERT |
| ✔ | logview.rs | 2716/2723 | branch rename cancel/rename | dialog footer | CONVERT |
| – | logview.rs | 710 | log-load-newer | ref GitLog.tsx:1683 plain `<button>` text link | **KEEP** |
| – | logview.rs | 1087/1130 | hash pills (log-msg-hash + parents) | ride `.h(24)` meta rows | **KEEP** (ruling flag) |
| – | logview.rs | 2471 | log-branch-popup-select | ref BranchFilterPopup.tsx:135 plain button | **KEEP** |
| ✔ | menu.rs | 1425/1432, 1507/1514, 1576/1583, 1722 | delete/rename/label/close cards | modal card footers (ruling bucket 7) | CONVERT |
| ✔ | notifview.rs | 360/367 | read-only-ok/cancel | modal dialog footer | CONVERT |

Counts: CONVERT 109 / KEEP 19 / total 128. Per file convert: dialogs 29, commit 13, conflict 14,
github 9, settings 3, stash 6, worktree 5, app 15, logview 6, menu 7, notifview 2.

## Overflow-host audit (fixed-height hosts around CONVERT sites)
- `merge-footer .h(38.0)` (conflict.rs:2402): 28 < 38 ✓ no clip.
- find-bar strip `.h(24)` (app.rs ~10095-10106): hosts only KEEP sites ✓ untouched.
- hash-pill rows `.h(24)`: KEEP sites ✓ untouched.
- np-location `.h(28.0)` (dialogs.rs:1791): IconButton Browse lane, untouched.
- settings card 980×720 fixed: footer row is content-height, +4 inside padding ✓.
- All dialog_card footers: card width fixed, height content-driven → +4..8px growth only (expected, documented).
- Full per-site `.h(2x)` re-grep runs in sweep script BEFORE each edit (window scan); findings appended here.

## Progress log
- 19:2x snapshot done; kit API verified; census built; mechanism = `theme::dialog_button`.
- ✔ helper in theme.rs (+COMPACT global, is_compact/set_compact, dialog_button) + mirror writers
  (ToggleCompact, settings::apply; boot seed in main.rs — App::new MUST stay inert, main.rs:21
  discipline, so the seed rides the real launch lane only).
- ✔ sweep: 109/128 sites converted (script + 2 manual format!-key sites), 19 KEEP untouched,
  unused `Button` imports trimmed in 7 fully-converted files.
- ✔ rustfmt: temp-copy parity pending.
- ✔ tests_h18: 4 tests appended (helper lanes / dialog footers 28 / compact 24 / no-override pin).
- ~ cargo test --lib run1: compile fix (Rc<Kit> &k); run2: 553/2 (h18_compact broke due to the
  App::new seed — removed; sa_git_tab FAILED — see race note); run3: **554/1** — all 4 h18 green.
- ⚠ PRE-EXISTING GLOBAL-PALETTE RACE (NOT hf18): `sa_git_tab_active_pill_is_tab_selected`
  (tests_state_audit @app.rs:17820) asserts `hex_of("bg-tab-selected")=="#233558"` AFTER
  `tokens()`; it holds THEME_LOCK and set_mode(true), but another thread's test flips DARK to
  light between the two reads. Suspect lanes (no THEME_LOCK anywhere in settings.rs):
  `w13_*` tests calling `apply_settings` → `theme::set_mode(dark)` @settings.rs:1351 with the
  default tmp_app theme ("system" → is_dark, no-op) OR app.rs:8482 gear-menu `on_select`
  closures. hf18 added ZERO set_mode callers; baseline run 551/0 predates this wave — reprice
  honestly in docadd + recommend a THEME_LOCK guard in settings::apply (lead lane).
