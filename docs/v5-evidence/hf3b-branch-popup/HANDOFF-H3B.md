# HANDOFF-H3B · hotfix-3b Branches popup (worker hf3b-branchpopup)
repo E:\\AIProjects\\gitrune branch rune-v5 HEAD 8febbd3

## Status (living file) — updated every turn
- turn 4: RECON done (see reference facts). Baseline `cargo test --lib -j 2` running in background (job pwsh-3beadc75b13e4b37 -> %TEMP%\\v5h3b\\baseline-test.txt).

## Reference facts (verified against actual source this turn)
- BranchWidget.tsx:128-134 POPUP_ACTIONS = Update Project…/Commit…/Push…/New Branch…/Checkout Tag or Revision… (groups sync|branch, separator between groups per branches.ts:141-157).
- render top->bottom: search row (SearchField + IconButton 'Fetch' + gear OptionsButton) THEN list rows = actions first, separator, Recent/Local/Remote/Tags groups (branches.ts:219,281-282; BranchWidget.tsx:437-480). So actions come AFTER the search field, BEFORE groups.
- Group labels verbatim 'Recent' 'Local' 'Remote' 'Tags' — NO counts (branches.ts:267-277). User's 'Local (3)' = IDEA paraphrase; we follow reference.
- Default expansion (branches.ts:218 + 267-277): recent open; local open only when Recent empty; remote closed; tags closed; non-empty query forces every group open and DROPS the Recent group (branches.ts:266,218).
- sort within group: current(0) -> favorites(1) -> rest(2), localeCompare by full name within rank (branches.ts:159-171). CONFIRMED.
- favorites rule: stored==null -> DEFAULT_FAVORITES ['main','master'] (remote: shortRemoteName parity) branches.ts:291-297; key openidea.vcs.favoriteBranches:<root> branchOps.ts:690; first toggle seeds base from currently-shown defaults branchOps.ts:709-726.
- recents key openidea.vcs.recentBranches:<root> branchOps.ts:17; STORE cap = pushRecent max 20 (branches.ts:287-289), DISPLAY cap = MAX_RECENT 5 (branches.ts:179-188); current excluded at display; recorded on checkout success via rememberBranch (branchOps.ts:29-36). RECON CORRECTION: 'cap 5' is the display slice, not the store.
- tags comparator sortTags: b.localeCompare(a,{numeric:true}) = newest-version-first (branches.ts:190-192); tags default-collapsed; activate opens tagMenu; tagMenu Checkout = checkoutDetached (detached HEAD) (branchMenu.ts:135, branchOps.ts:139-141).
- prefixTreeRows: per level pinned leaves first, then folders sorted by name asc, then rest; folder default open = recent group OR top-level remote folder OR folder containing current (branches.ts:75-136).
- search placeholder single-root: 'Search branches and actions' (BranchWidget.tsx:436); `Search branches of {repo}` appears only for a repo SUBMENU in the multi-root panel (:436 root branch, 745 aria). list aria 'Branches' (:475), popup aria 'Git Branches' (:298). empty: 'No matching branches' / 'Loading…' (:477). multi placeholder 'Search for branches, actions, repositories' (:698).
- gear items: 'Group by Prefix'/'Show Recent Branches'/'Show Tags', key openidea.vcs.branchesPopup.options (BranchWidget.tsx:142-204). RECON CORRECTION: Show Tags row is OMITTED when tags.length==0, not greyed (:203).
- branch row: current -> current-branch icon + 'current' text tag; others star <button> toggle aria 'Add to Favorites'/'Remove from Favorites', aria-pressed, icon star/star-outline (BranchWidget.tsx:864-901). group row aria-expanded + chevron-down/right (GroupRowView :813-826).

## Our-side facts (verified)
- popup = app.rs:7464-7547 branches_popup(): flat kit Menu: 5 action rows -> Separator -> model::branch_rows (model.rs:962-991 Local/Remote MenuEntry::Label sections). branch_query (app.rs:217, TextEdit) filters rows but NO input rendered (dead field) — matches recon.
- dispatch 'vcs.branches' actions.rs:938 => Outcome::VcsBranches (opens s.branch_popup). checkout choke point app.rs:3642 checkout_branch() -> spawn_git_notice(engine.vcs_checkout). logview checkout arms TBD grep.
- blob lane: log.rs:1251-1362 (bookmarks/options/session json + write_json_atomic) under engine.config_dir(); GITRUNE_RECENTS_DIR env override engine.rs:1187-1200; vcs_tags engine.rs:360.
- evidence hook --evidence-action <id> app.rs:3345-3355.
- kit Menu = simple rows (no rich rows/chevrons/input) -> plan: custom overlay panel like stash cards for the popup body, mounted via overlay layer when branch_popup.is_open(). VERIFY overlay rects are real this rev (hf3a E3 lesson) before relying on taps.

## Plan
1. new src/branches.rs: stores (recents/favorites/options json blobs per config dir) + faithful build_branch_rows port (groups/folders/rank/tags/search) + unit tests (~8-10).
2. app.rs: replace flat menu body with panel: search TextEdit row (placeholder verbatim, aria) + Fetch + gear rows; tree rows with chevron a11y (expanded state), folder rows toggle, branch rows checkout + star toggle; gear opens options Menu (3 rows checked); record recent on checkout success choke point; keep vcs.branches dispatch ids + keys branch-row-* stable.
3. tests +6ish incl. real Runtime layout probe of open popup (search field key + group headers).
4. evidence %TEMP%\\v5h3b: seed demo copy w/ feat/login feat/ui fix/crash, origin remote + remote branch, tags v1.0 v2.0; 8 scenarios per brief; 20+ asserts; regression re-run of hf3a E5a + gap3 a2 scripts.
5. docs v5-log hotfix-3b section.


## Progress log
- turn ~110: **branches.rs WRITTEN + 12/12 tests green** (`cargo test --lib -j 2 branches::` -> %TEMP%\v5h3b\branches-test2.txt; 456 baseline filtered out intact). Contains:
  * pure model Br/PopupRow/PopupRowKind + build_popup_rows (faithful branches.ts:203-283 port: actions first + group separators, tree separator, Recent->Local->Remote->Tags, expansion defaults recent open/local open-when-no-recent/remote+tags closed, query forces open + drops Recent, prefixTreeRows pinned->folders->rest, defaultFolderOpen, sortTags numeric reverse, byRank current->fav->alpha),
  * push_recent (store cap 20) + recent_local (display cap 5, current excluded) + is_favorite_branch/toggle_favorite (seed-from-defaults first edit) + short_remote_name,
  * PopupOptions {groupByPrefix,showRecent,showTags} default all true,
  * ProjectStores per-root json blob `branches-popup.json` {projects:{root:{recentBranches,favoriteBranches,options}}} + load/save/remember_branch (atomic tmp+rename lane),
  * row_key() sanitizer for element keys (github.rs:3198 precedent),
  * 12 unit tests incl. recon corrections (store 20 vs display 5; query drops recent; local collapses when recent shows; folder keys `folder:local:feat`; branch keys `recent:dev`/`local:feat/login`).
- lib.rs: `pub mod branches;` added (1 line).
- NEXT (in flight): app.rs rewrite of branches_popup(): keep kit Menu open_state trigger lane (MenuEntry::Custom body = search row + tree rows + footer gear); branch_widget records nothing; checkout choke point = app.rs:3642 checkout_branch -> on success remember_branch; logview checkout arm goes through the same fn; dialogs.rs:665 checkoutRevision also uses checkout_branch (tag/revision -> records too; reference records only branches on checkoutRevision lane? branchOps.ts:199-209 performCheckout has NO rememberBranch -> deviation: we skip remembering for detached/revision lanes: implement via flag on checkout path).
- DESIGN DECISIONS:
  * popup body = single MenuEntry::Custom(column): search TextInput (placeholder verbatim 'Search branches and actions', label same; keys branch-search) + Fetch icon button (dispatch vcs.fetch) + OptionsButton row (gear -> opens second Menu state branch_options on click point? SIMPLER: rows INSIDE the same popup like reference gear menu -> kit Menu submenu not available from custom row: use a second MenuState s.branch_options_menu with .at(point) - store press point from on_secondary? For a plain tap row we lack the point -> use anchored() on the gear row key OR fixed at(x,y) from a custom TextEdit? Plan: tap gear row sets s.branch_options_open=true and the options Menu mounts with .at() = last pointer from on_press-with-point lane (El::on_secondary_press gives point for right click only). Alternative accepted: options menu anchored at popup min-width right edge via Menu .at(x,y) computed from s.branch_popup_at (set when widget clicked: the trigger's on_press gives no point... use PointerEvent? on_press handler has no point. Use `tx.press_point()` inside on_press -> El::on_press handler receives Tx; Tx::press_point() -> Option<PointerEvent> EXISTS (rune-el tx/press.rs:91)! Take window x/y from it.
  * rows: action rows plain MenuItem items (keep keys branch-action-<id>); tree rows custom elements: group header rows (chevron glyph + label; role=button; a11y expanded; key branch-grp-<key-sanitized>), branch rows (icon current-branch/star + label + 'current' text + tap = checkout, star sub-element = toggle favorite key branch-star-<name>), tag rows (tap = detached checkout per reference tagMenu Checkout = checkoutDetached; single-click on reference row OPENS the submenu, not checkout! BranchWidget.tsx:394 activate->openMenu. Deviation: our kit popup has no per-row submenu; row tap = checkout + tooltip 'Checkout (detached HEAD)'; declare.)
  * favorite toggle needs live re-read: after toggle re-load stores + bump revision (rows rebuild next frame).
  * checkout_branch success: record in notice_poll? NO -> the job thread knows: extend spawn_git_notice job closure to call branches::remember_branch(dir, root, name) on Ok; but the ACTUAL new HEAD name matters (reference remembers branch?.head after refresh). Simplest parity: remember the CHECKED-OUT ref name (for local branches that equals the new HEAD). The reference remembers previous + new (branchOps.ts:154-156) -> our remember helper takes &[(name)]: call for previous head + target on success (both local-branch-filtered? reference rememberBranch does not filter remote; display filters local only). Implement: on job success (inside closure we have Engine): read e.branch_label(); remember(previous_head) + remember(new head) — matches :154-156 exactly.
  * tags load: s.branch_tags: Vec<String> refreshed on popup open (VcsBranches outcome) + after checkout jobs (notice_poll).
  * favorites: s.branch_favorites: Option<Vec<String>> + s.branch_options: PopupOptions loaded at open from branches::load_stores; toggles persist immediately.


## Progress log (cont.)
- turn ~220: app.rs popup panel rewritten: branches_popup() = kit Menu(trigger, open_state, min_width 380) with ONE MenuEntry::Custom body = search row (TextInput placeholder/label 'Search branches and actions', key branch-search, autofocus) + Fetch/Options buttons + branch_options_rows gear block + tree rows via branch_popup_row (group/branch/tag/action/section); branch_key Enter/arrows lane; branch_activate lane (pending_actions deferred dispatch for actions); checkout_lane(s, rev, remember) choke point (branch rows record previous+new HEAD on job thread; detached lane records nothing); vcs.branches outcome loads tags + 3 stores; close_project resets; icons.rs +STAR/STAR_OUTLINE/TAG (verbatim openidea/vcs svg bodies, currentColor per balloon precedent); dialogs.rs run_checkout_rev -> checkout_revision_detached; lib.rs mod branches.
- turn ~226: INCIDENT (self-report): a pwsh .Replace patch corrupted 356 non-ASCII chars in app.rs (PS string round-trip). RECOVERED by restoring app.rs from `git show HEAD:...` bytes via node (0 git writes; FFFD=0) and re-applying every edit with the edit tool. Rule: NEVER text-patch Rust sources through pwsh; use the edit tool or node.
- turn ~236: build blocked by user/lead window holding debug exe — lead confirmed PID 15504 was HIS 3a reverify window and closed it; rebuilt 22:46:20 (build2.log). PID 12384 = release = user window, untouched.
- turn ~244: tests 474/474 (456 baseline + branches.rs 12 + app.rs hf3b_* 6; two real-Runtime popup layout probes incl. group-header order + search-above-actions + tag numeric order + query drops Recent).
- evidence driver hf3b.py (70 checks, E1/E1b..E8d): run1 64/70 (6 expectation bugs: dump role name list-box, query keeps folder headers per reference (open force), E5b Local collapsed default so current row not mounted -> tap Local, e5c ran after E5 checkout so feat/ui was current+excluded, E8b/E8c coords assumed icons-only 283 while run dir had named stripe 60 -> separate fresh rec, aria helper roles).
- run2/3/4: harness env flakes: FileExistsError after rmtree(ignore_errors) on READ-ONLY git pack files -> robust_rm now cmd /c rd /s /q.
- run5 = 69/70 (last fail = same helper role list). run6 = final: E1 aria check switched to op(key) lookup + NEW check: search input name+placeholder verbatim.
- blobs live per-run under %TEMP%\v5h3b\rec-<tag>\branches-popup.json (E4 favoriteBranches=[main,dev]; E5 recentBranches=[feat/ui,main]; E6b options.showTags=false persist+rerun).
- model.rs: kept model::branch_rows (still unit-tested) with NOTE it is superseded by branches.rs for the popup (avoid churn to a tested API).
- docs pending: v5-log 3b section + this file finalize.


## FINAL (turn ~280) — DELIVERED
- gates: cargo test --lib -j 2 = **474 passed / 0 failed** (test-final.log; 456 baseline + branches.rs 12 + app.rs hf3b_* 6).
- cargo check --all-targets -j 2 = 0e/0w (check-final.log). build exe 22:46:20 (build2.log).
- evidence run6 = **71/71 PASS** (evidence-run6.log + results.json; run1 64/70, run2-4 harness flakes, run5 69/70).
- docs/v5-log.md: hotfix-3b section appended (现象/现状核对+4条recon修正/实现/D-77..D-81/取证表/纪律/过程记账/缺口账 g03 PART→绿+行菜单仍PART/交付文件/lead-verify/末行空复验).
- files for lead commit: apps/desktop/src/branches.rs (new +877), lib.rs (+1), app.rs (+~700/-74), icons.rs (+25), dialogs.rs (+5/-2), model.rs (+3 NOTE), docs/v5-log.md.
- NO git writes to the working repo (status shows only M/?? of these files; evidence git commands ran ONLY inside %TEMP%\v5demo\shop-h3b copy + its bare origin). User windows untouched (12384 release left running; 15504 was lead's own window, lead closed it).
- Remaining known gaps (PART, honest): D-78 per-row branch/tag context menus (W14); star hover-reveal fidelity (D-79); upstream trailing text on rows omitted (pre-existing NOTE g03-14); multi-repo panel (D-81); reference ←/→ submenu semantics mapped to collapse/expand.


## FINAL-2 (turn ~310)
- post-refactor gates: check --all-targets 0e/0w (check-final3.log), tests 474/474 (test-final2.log), exe 23:11:19 (build3.log).
- evidence **run7 = 71/71 PASS on the FINAL tree** (evidence-run7.log; results.json regenerated by run7: exe_mtime recorded there; pids list = own Popen ids only).
- run6 (69->71 fix) was on the pre-wrapping exe 22:46:20; run7 re-proves the same 71 asserts after the line-wrap refactor (no behavior change).
- state: READY for lead commit. Files: apps/desktop/src/{branches.rs(new),lib.rs,app.rs,icons.rs,dialogs.rs,model.rs} + docs/v5-log.md.
