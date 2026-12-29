# h14 live before/after table (driver h14.py; before=exe-before 03:48:10, after=fixed 05:56:08)

| check | before | after | cite |
|---|---|---|---|
| git: strip band h | 30.0 | 28.0 | Tabs.module.css:15 .compact 28 (AUDIT #9) |
| git: tab pill h | 24.0 | 22.0 | css:34-36 calc(28-6), min 22 (AUDIT #9) |
| git: pill centre inset | 3.0 | 3.0 | (28-22)/2 items_center |
| log: graph cell left pad | 0.0 | 8.0 | GitLog.module.css:185 padding 0 8px -> graph inside (AUDIT #4) |
| log: subject after graph gap | 8.0 | 8.000000000000057 | flex gap 8 :184 |
| log: row pitch stays 26 | 26.0 | 26.0 | headline rows 26/pitch 26 EXACT |
| log: author col w | 130.0 | 130.0 | css :260 col lane 130 |
| log: date col w | 120.0 | 120.0 | css :266 col lane 120 |
| stripe: label line box | 12.0 | 13.2 | 11 x 1.2 ToolWindows.module.css:290-292 (AUDIT #11) |
| stripe: label rect h | 12.0 | 13.2 | laid-out box snaps 1/64pt |
| stripe: named button w | 56.0 | 56.0 | STRIPE_DEFAULT 56 unchanged |
| log: rows loaded (>=5) | 5 rows | 5 rows | merge repo shop-m12b |
| tree: icon->label effective gap | 5.0 | 6.0 | Tree.module.css:50 gap 4 + :123 .icon mr 2 (AUDIT #13) |
| balloon: body-bearing notification adopted | ids=[2] | ids=[2] | vm1 R8 fetch-failure lane (error = sticky balloon) |
| balloon: stack bottom anchor | 854.0 | 854.0 | g19 900-30-16 (ma test) |
| balloon: body font size | 11.0 | 13.0 | Feedback.module.css:171 --fs-ui 13 (AUDIT #12) |
| balloon: body wraps >=3 lines @13 | h=12.0 lh=12.0 -> 1.00 lines | h=80.0 lh=20.0 -> 4.00 lines | kit wrap lane on (.toastBody wraps, css :171-180) |
| balloon: card grew past the 11px single-line era | card h=64.0 | card h=132.0 | 68/84 was the clipped one-line box (hf6 era) |
| balloon: toast radius | 8.0 | 10.0 | css:127 --radius-popup-large 10 (AUDIT #10 toast row) |
| balloon: title x lane | 40.0 | 40.0 | pad14+icon16+gap10 EXACT |
| dialog: new-branch card w | 420.0 | 420.0 | ma #1 width stayed (radius-only, AUDIT #10) |
| dialog: card centred x | 720.0 | 720.0 | 1440/2 box honest |
| dialog: card radius | 8.0 | 10.0 | --radius-dialog 10 live (tokens.css:270, AUDIT #10) |
| dialog: field w = card - 2*pad | 388.0 | 388.0 | padding 16 lane unaffected |
| dialog: gear button radius stays 8 | 8.0 | 8.0 | title-bar popup lane NOT moved (tokens.css:268) |
