# Button-band ruling paper — kit Button renders 24 where the reference says 28
**Wave** hotfix-15 · **Repo** `E:\AIProjects\gitrune` @ `rune-v5` HEAD `0c8c2a9` (read-only; NO kit
edits, NO src edits in this lane) · **Author** hf15-clock7 (sole src writer; this doc = decision
paper only).
**Oracle** `docs/v5-evidence/metrics-audit/AUDIT.md` + `audit.json` row:
`pr / gate button height` spec **28** measured **24** Δ **−4**, severity **known-deviation** —
`"cite": "Button.module.css:8-9 height var(--h-button)=28 (tokens.css:266)"`,
`"known": "SYSTEMIC: rune-kit Button renders 24 (h-control), not 28 (h-button) — the same −4 affects
commit-button and every kit Button (r0b commit-button measured 24); a fix lives in the kit
palette/theme, shell-side per-El .h() patching would fork the primitive — triage, not a one-liner"`.
(Lead's brief numbers this row "AUDIT #7"; in AUDIT.md's own ranking table the −4 button-band row is
the **pr/gate** known-deviation row — same defect, one cite chain. AUDIT #7 in the ranking table is
the editor tab gap, already FIXED. Noted for the record; the ruling below is about the 24-vs-28 band.)

---

## (a) Exact shell constants — where the 24 comes from

The band is NOT a shell constant. It is the **vendored kit's built-in table**, reached through
`rune-kit` (git dep, rev `fe9b5cfd…`, `apps/desktop/Cargo.toml`), pinned read-only by the V5
directive ("engine crates read-only"; the same discipline covers the kit).

| Fact | file:line | Value |
|---|---|---|
| Kit push-Button height table ("as macOS 27 NSButton measures 16/20/**24**/28/36") | `…rune-kit-core/src/tokens/metrics.rs:79` → `ButtonMetrics::kit` `regular: m(24.0, 12.0, k.radius.md, 16.0)` | **24.0** = the default `.build(&k)` height |
| Same table, `small` lane | `metrics.rs:78` `small: m(20.0, 10.0, …)` | 20.0 |
| Same table, `large` lane | `metrics.rs:80` `large: m(28.0, 14.0, …)` | **28.0** — the reference value ALREADY EXISTS as the kit's Large size |
| Button resolves the table | `…/src/controls/actions.rs:350-355` — `Size::Control(c) => … (m.height, …)` with `m = k.metrics.button.unwrap_or_else(ButtonMetrics::kit)` | shell never overrides |
| Default size of a `Button` | `actions.rs:111` `size: Size::Control(ControlSize::Regular)` → Regular → 24 | |
| Override HOOK (exists, unused) | `metrics.rs:184` `pub button: Option<BySize<ButtonMetrics>>` on `Kit::metrics` | shell sets NONE today |
| Shell kit builder (palette/typography only, metrics untouched) | `apps/desktop/src/theme.rs:436-525` (`gitrune_theme()` builds `Kit { … ..base }`, retunes `c:` + `kit.ty.*`, NEVER `kit.metrics.button`) | |
| Shell call-sites that DO pin a height per-El | `.h(24.0)` × ~40 (dialogs/logview/worktree/settings/github/menu/notifview/app — hand-rolled row buttons), `.h(28.0)` × 10 | mostly toolbars/fields, not kit Buttons |

**Shell Button census** (verified by a cfg(test)-aware split — `btn_census.py` in this dir):
**128 render-side kit Buttons, 0 test-side** — `dialogs.rs` 29, `app.rs` 17, `github.rs` 16,
`conflict.rs` 14, `commit.rs` 13, `logview.rs` 10, `menu.rs` 7, `stash.rs` 6, `worktree.rs` 5,
`notifview.rs` 2, `settings.rs` 9. (Audit note: a first pass mis-split settings.rs — its
`#[cfg(test)]` at :1130 gates ONE helper fn; the real `mod tests` starts at :3913, so all nine
settings buttons — proxy/keymap/issue/git pages + the card footer OK/Cancel/Apply — are render
code.) `control_size(...)` is used 13×, all on **IconButton**
(toolbar small icons) — no kit Button opts into Small/Large.

## (b) Reference cites — which component uses which token

| Token | tokens.css | Who consumes it |
|---|---|---|
| `--h-button: 28px` | **:266** | `src/ui/Button.module.css:9` `.button { height: var(--h-button, 28px) }` — the DEFAULT push-button lane (primary/secondary dialogs: CommitView.tsx:1091/1095/1106 commit buttons, Dialog.tsx:81 footer buttons, AboutDialog, project-trust, MainToolbarDialog) + `Details.module.css:424` |
| `--h-control: 24px` | **:321** | `Button.module.css:29` `.small { height: var(--h-control) }` — `size="small"` buttons (~19 call sites: FindBar, ChangesPanel, ReviewToolbar, CreatePanel, CommitPicker…); also `Select.module.css:32`, `Keymap.module.css:47/145` |
| `--h-field: 28px` | :265 | TextInput fields (`Welcome.module.css:286`) |
| `--h-row: 24px` | :262 | list rows |
| BarButton `.status` 22 / `.title` 28 | `BarButton.module.css:26/34` | status-bar widgets (shell `statusw::BUTTON_H=22` ✓) / main toolbar |
| `--h-button: 24px` (compact) | **:1461** `[data-compact]` | the whole 28 lane COLLAPSES to 24 in compact mode — i.e. the shell's current non-compact rendering equals the reference's COMPACT rendering |

So the reference ships THREE button lanes: **28 default / 24 small / 22 statusbar**. The kit ships
five sizes 16/20/24/28/36; the shell uses exactly one of them (Regular=24) for every Button and
never taps the size API — hence the uniform −4 on dialog buttons and the uniform **+2** on
`size="small"` dialogs/toolbars IF those were switched too.

## (c) Blast radius — surfaces that change height if the default lane moves 24→28

| Surface (render call-sites) | file | Buttons | Height Δ | Layout risk | test re-pins (grep) |
|---|---|---|---|---|---|
| Dialog footers: reset-remote, pull, merge, rebase, branch ops ×2, OK/Cancel ×~8, remove, delete ×2, checkout, worktree-add | dialogs.rs:1049-1836 | 29 | 24→28 | footer rows +4; cards are fixed-h `.w` but height is content-driven → all dialog cards grow ~4-8px | **0** (no test asserts dialog button heights; grep `presented("…-ok|-cancel")` = 0 hits) |
| Commit panel: Commit/Push dropdown, commit-options Close, rollback Cancel/Rollback, changelist OK/Cancel, move OK/Cancel, delete OK/Cancel ×2 | commit.rs:2519-3141 | 13 | 24→28 | commit form column +4; r0b `commit-button` rect measured 24 in the AUDIT dump — live delta, no unit pin | **0** unit, 1 live dump row (r0b) |
| Conflict widget + merge-confirm rows | conflict.rs:2006-2434 | 14 | mixed: the 28 `.h(28.0)` wrapper lanes stay | card h +4 | 0 |
| PR surface: retry/labels/create-PR/checkout dialogs | github.rs | 16 | 24→28 | the ORIGINAL gate-button row (audit "pr/gate") lands EXACT | 0 |
| Log dialogs (paths filter, branch create/rename) + "Load Newer Commits" + hash pills | logview.rs | 10 | 24→28 | hash pills ride 24 rows → +4 row band? rows are `.h(24.0)` fixed → clip risk | **1** — `h14/hf13` family pins nothing here, but `logview` row lanes reuse `.h(24)`; re-verify r2/r4s dumps |
| Status/tabs popups (unsaved Save/Don't Save, goto Create/Cancel, find Replace ×2) | app.rs | 17 | 24→28 | unsaved-card +8; find bar rows are `.h(24)` → Replace buttons 28 > 24 row → **clip/overflow cascade** | 0 unit; find-bar live rows in r-suite |
| Menus (delete/rename/label cards) | menu.rs | 7 | 24→28 | +4 | 0 |
| Settings card footer OK/Apply/Cancel + page buttons (Check connection…, Restore Defaults, Add … Pattern, Test) | settings.rs:2321/2485/2872/2879/2886/2995/3807/3814/3821 | 9 (ALL render-side — the cfg(test) at :1130 gates one helper only; `mod tests` @3913) | 24→28 | card is fixed 980×720; footer row +4 inside | 0 (no test pins footer button heights) |
| Stash dialogs (Create Stash/Cancel, drop OK), worktree dialog | stash/worktree | 11 | 24→28 | +4 | 0 |
| notifview action rows | notifview.rs | 2 | 24→28 | balloon card auto-height ✓ (stack anchor 854 pinned by `ma_balloon_bottom…`) | **1** — anchor pin re-runs green (card grows upward) |

**Test-repin total: 1 unit assert** (`app.rs:17262` `hf13_diff_toolbar_band_is_40` pins `b0[3]==24`
— those are the hand-rolled `diff_button .h(24.0)` rows, NOT kit Buttons; it only re-pins if the
diff lane is swept too) **+ re-capture of ~8 live dumps** (r0b commit-button 24→28, r2/r4s log
lanes, dialogs suite, PR g15 row flips from known-deviation to EXACT). No unit test currently
encodes a kit Button height → near-zero re-pin tax. **Geometry cascade**: the find-bar Replace row
(`app.rs:10095-10106` inside a `.h(24.0)` strip) and logview hash pills (`.h(24.0)` rows) would
overflow a 28 button — those surfaces need `size="small"`/`.h(24)` exemptions, which is exactly why
the audit said "not a one-liner".

## (d) Options

**A — switch the whole kit Button default to 28** (`kit.metrics.button = Some(BySize { regular: 28 …})`
in `theme.rs::gitrune_theme().build`, 1 override + size-table retune):
+ one hook, no primitive fork, every dialog footer lands on `--h-button` exactly;
− the two `.h(24)` strip hosts above clip; ~8 live dumps shift; compact mode then needs a SECOND
table (reference compact = 24; a single static override can't switch with `s.compact` — the kit
builder closure DOES re-run on theme rebuild, so it *could* read the compact flag, but today
`gitrune_theme()` is mode-keyed only by dark/light, not compact).

**B — split lanes per component (recommended):** keep kit Regular at 24 (== reference `size="small"`
/ compact `--h-button`), and move the DIALOG/PRIMARY lane to the kit's existing **Large=28** by
adding ONE shell-side helper (e.g. `kitbtn::dialog(...) = Button::new(..).control_size(ControlSize::Large)`)
applied at the ~60 dialog-footer/commit/PR call-sites that correspond to the reference's DEFAULT
lane; toolbars/inline strips (find bar, hash pills, log dialogs' compact rows) KEEP Regular.
Optional tightening: remap `BySize{large:28, regular:24}` explicitly so future sizes stay honest,
and switch the table on `compact` inside the theme closure so Large collapses to 24 when compact —
mirroring `:1461`.
+ matches the reference's THREE-lane reality (28 dialog / 24 small / 22 statusbar); status-bar
`BUTTON_H=22` already exact; zero clips; blast radius limited to footers (+4 card height only).
− ~60 call-site edits (mechanical), one new helper, and the audit's "systemic" row gets a
per-surface ruling table instead of one flip.

**C — declare the density deviation (D-83 family):** add a v5-log deviation "kit Button band 24 ==
reference compact/small lane everywhere; 28 only via explicit `.h(28)` (already true in 10 lanes:
conflict.rs:2294, dialogs.rs:1192/1374/1387/1682/1721/1773/1792, settings.rs:3672, logview.rs:2537/2609/2685,
worktree.rs:941, app.rs:11502)" and close the row.
+ zero code risk; many of those `.h(28)` wrappers show the shell ALREADY hand-patches 28 where the
reference demands it — evidence the deviation is half-declared already;
− leaves the headline dialogs (commit/PR/stash/worktree footers) permanently −4 vs spec, and the
hand-patch pattern is precisely what the audit warned forks the primitive.

## Recommendation
**B (split lanes), staged**: B1 = commit footer + PR gate + settings/worktree/stash/dialog footers
(~60 sites → `.control_size(Large)` via one helper), B2 = re-capture g15/r0b/live dialog dumps,
B3 = compact-aware table remap if the W14 chrome pass wants 24-in-compact symmetry. Rationale: A is
the "one-liner" the audit explicitly vetoed (clip cascade in `.h(24)` hosts + no compact lane); C
leaves ~20 user-visible dialog buttons off spec when the kit already HAS a 28 lane with the right
padding/radius built in. Risk of B: mechanical call-site sweep (each site is a 1-line diff), zero
unit re-pins, ~8 live dumps to refresh; if B lands in a later wave it should ride the same suite
pass as the slice-2 "compact tab band" leftovers.
*No kit edits. No implementation in this wave.*

## Census method (reproducible)
- `rg '(?<!Icon)Button::new\(' apps/desktop/src` → 128 total; cfg(test)-MODULE-aware split
  (block boundaries, not bare attribute lines) → **128 render-side / 0 test-side**.
- `rg '\.h\(24\.0\)|\.h\(28\.0\)' apps/desktop/src` → 43/12 hits (hand-patched lanes).
- `rg 'presented\(".*(ok|cancel|button)"\)' src tests` → the height-repin grep above (1 hit, hf13 diff lane).
- kit table: `%USERPROFILE%\.cargo\git\checkouts\rune-c9b805e9ed8a3730\fe9b5cf\crates\rune-kit-core\src\tokens\metrics.rs` (ButtonMetrics::kit), `controls/actions.rs:350-355` (resolution), `tokens/metrics.rs:184` (`metrics.button` hook).
