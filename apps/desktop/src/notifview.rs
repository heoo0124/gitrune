//! W8 (G19) + G18: the notification RENDERING — the bottom-right balloon stack, the
//! Notifications tool window history list, the stripe badge, the footer's "Status Bar
//! Widgets" menu and the read-only confirm dialog.
//!
//! Spec sources (read for this slice, file:line in the comments):
//! * `src/workbench/Notifications.module.css:1-17` — `.stack{position:fixed;right:78px;
//!   bottom:calc(--h-statusbar + 16px);display:flex;flex-direction:column;
//!   align-items:flex-end;gap:8px;pointer-events:none}`.
//! * `src/workbench/Notifications.tsx:18,104-120` — MAX_BALLOONS 3, newest at the BOTTOM
//!   (`filter(balloon).slice(0,3).reverse()`), the whole stack hidden while the tool window
//!   is visible (:112), `aria-live="polite"` (:114).
//! * `src/ui/Feedback.tsx:135-186` + `src/ui/Feedback.module.css:117-198` — the Toast
//!   anatomy: 340px wide, padding 14px 34px 14px 14px, gap 10, 16px level icon, head row
//!   (title flex 1 --fg-strong 600 + optional muted meta 12px), body (--fg-secondary,
//!   max-height 40vh scroll), action row (gap 14, `.link` --link), absolute close
//!   IconButton "Dismiss" icon 12 at top/right 8.
//! * `src/workbench/Notifications.module.css:29-48` — history `.entry`: width 100%, no
//!   border except a 1px --border bottom, no radius/shadow/background.
//! * `src/workbench/statusBarWidgets.ts:18-44` + `StatusBar.tsx:50-54` — the footer menu.
//! * `src/editor/core/fileAttributes.ts:13-17` — the read-only confirm texts.

use rune::{Align, Cx, El, Side, col, row, text};
use rune_kit::{ButtonVariant, Kit, Menu, MenuEntry, MenuItem};

use crate::app::{self, App, glyph};
use crate::icons;
use crate::notify;
use crate::theme;

const W: f32 = notify::TOAST_WIDTH;

/// The bottom-right balloon stack (`Balloons`, Notifications.tsx:104-120) pushed into the
/// view's overlay layer, so it draws above the islands like the reference's
/// `--z-dialog - 1` fixed layer.
///
/// Geometry: the container is anchored to a zero-height rect sitting ON the status bar's top
/// edge, `Side::Top` + `Align::End` + gap 16 → its bottom lands at `--h-statusbar + 16` and
/// its right edge at `right: 78px` (Notifications.module.css:4-5). Flipping and the 8pt
/// window margin are off so a tall balloon never drops below the bar.
pub fn balloon_stack(s: &App, k: &Kit, cx: &mut Cx<App>, layer: &mut Vec<El>) {
    // :112 — balloons are hidden entirely while the list is open.
    if s.tw.is_visible("notifications") {
        return;
    }
    let balloons = s.notices.balloons();
    if balloons.is_empty() {
        return;
    }
    let (ww, wh) = cx.window_size();
    // The reference anchors the stack `bottom: calc(--h-statusbar + 16px)` where --h-statusbar is
    // 30 (tokens.css:264) — NOT the 34px bar rect (StatusBar.module.css:3 adds +4). Metrics-audit
    // fix: the anchor line rides 4px above the bar's top edge so the balloon bottom lands on the
    // spec line 854/866 (= window − 30 − 16), matching the reference to the pixel.
    let bar = (if s.compact { crate::statusw::BAR_H_COMPACT } else { crate::statusw::BAR_H }) - 4.0;
    let rect = [(ww - notify::STACK_RIGHT - W).max(0.0), (wh - bar).max(0.0), W, 0.0];
    let mut stack = col()
        .key("notif-stack")
        .role("status")
        .label("Notifications")
        .w(W)
        .shrink()
        .gap(notify::STACK_GAP)
        // .stack { align-items: flex-end }: in a rune COLUMN the cross axis is horizontal;
        // every card is the same fixed 340 width, so cross-axis end == centre == start here
        // (the rect is what the dump asserts, and it is identical under all three).
        .items_end();
    // Newest-first in the store → reversed so the NEWEST renders at the BOTTOM (:108-111).
    for item in balloons.iter().rev() {
        stack = stack.child(toast_el(s, k, item, "balloon", false));
    }
    let stack = stack
        .anchored_rect(rect, Side::Top, Align::End, notify::STACK_BOTTOM_OFFSET)
        .anchored_flip(false)
        .anchored_margin(0.0);
    layer.push(stack);
}

/// The shared Toast renderer (`Toast`, Feedback.tsx:138-186). `history` rows keep the same
/// anatomy; only the close button's meaning and the meta column differ
/// (Notifications.tsx:96 dismissBalloon vs :156 removeNotification; :154 passes meta).
fn toast_el(s: &App, k: &Kit, item: &notify::Item, variant: &'static str, history: bool) -> El {
    let t = theme::tokens();
    let id = item.id;
    let key = format!("{variant}-{id}");
    let icon: &'static rune::Icon = match item.level {
        notify::Level::Error => &icons::STATUS_ERROR,
        notify::Level::Warning => &icons::STATUS_WARNING,
        notify::Level::Info => &icons::STATUS_INFO,
    };
    let tint = match item.level {
        // .level-info / -warning / -error (Feedback.module.css:131-145).
        notify::Level::Error => t.danger,
        notify::Level::Warning => t.warning,
        notify::Level::Info => t.info,
    };
    let actions = app::shown_actions(s, item);
    let own = item.actions.len();
    let mut main = col().gap(4.0).grow(1.0).min_w(0.0);
    // Head row: title + optional meta, baseline, gap 8, min-height 16 (:153-170).
    let mut head = row().items_center().gap(8.0).min_h(16.0);
    head = head.child(
        text(item.title.clone())
            .key(format!("{key}-title"))
            .font(k.ty.ui_medium)
            .color(t.fg_strong)
            .label(item.title.clone())
            .grow(1.0)
            .min_w(0.0),
    );
    if history {
        let meta = notify::Store::time_label(item.time);
        head =
            head.child(text(meta.clone()).key(format!("{key}-time")).font(k.ty.small).color(t.fg_subtle).label(meta));
    }
    main = main.child(head);
    if let Some(body) = &item.body {
        // .toastBody: --fg-secondary, wraps, scrolls at 40vh (module.css:171-180). The shell
        // lets the island clip it (rune text has no max-height scroll pair here, NOTE).
        // Hotfix-14 AUDIT #12: body font = --fs-ui 13 (Feedback.module.css:171 inherits the
        // 13px body copy — NO size override; was k.ty.small 11) and `.wrap()` — the kit default
        // is nowrap, which silently clipped the reference's wrapping lane (rect stayed 1 line).
        main = main.child(
            text(body.clone())
                .key(format!("{key}-body"))
                .font(k.ty.ui)
                .color(t.fg_secondary)
                .label(body.clone())
                .wrap()
                .w_full(),
        );
    }
    if !actions.is_empty() {
        let mut links = row().gap(14.0).mt(4.0).items_center();
        for (i, a) in actions.iter().enumerate() {
            let act = a.clone();
            let is_dsa = i >= own;
            links = links.child(
                text(a.label.clone())
                    .key(format!("{key}-action-{i}"))
                    .role("button")
                    .font(k.ty.small)
                    // .link: --link, hover --link-hover (module.css:187-193).
                    .color(t.link)
                    .label(a.label.clone())
                    .help(if is_dsa { format!("{} (stops popups for this group)", a.label) } else { a.label.clone() })
                    .on_press(move |x: &mut App, tx: &mut rune::Tx| {
                        app::run_notice_action(x, id, &act, tx);
                    }),
            );
        }
        main = main.child(links);
    }
    let body_el = row()
        .key(key.clone())
        .role(item.level.a11y_role())
        .label(item.title.clone())
        .w(if history { 0.0 } else { W })
        .shrink()
        .items_start()
        .gap(notify::TOAST_GAP)
        .pl(notify::TOAST_PAD_L)
        .pr(notify::TOAST_PAD_R)
        .pt(14.0)
        .pb(14.0)
        // Hotfix-14 AUDIT #10 companion (audit.json "toast radius" row): Feedback.module.css:127
        // `.toast` radius is --radius-popup-large 10 (tokens.css:269) — was the systemic popup-8.
        .radius(if history { 0.0 } else { theme::radius_popup_large() })
        .fill(if history { rune::Color::TRANSPARENT } else { t.bg_popup })
        .border_sides(
            if history { [0.0, 0.0, 1.0, 0.0] } else { [1.0, 1.0, 1.0, 1.0] },
            if history { t.border } else { t.border_popup },
        );
    let body_el = body_el.child(glyph(icon, notify::TOAST_ICON).color(tint)).child(main);
    // The close IconButton (Feedback.tsx:177-186): title/aria-label "Dismiss"
    // (text-catalog key; zh.json:468 = 关闭), icon 12, `.toastClose` at 8/8.
    let close = row()
        .key(format!("{key}-dismiss"))
        .role("button")
        .label("Dismiss")
        .help("Dismiss")
        .w(22.0)
        .h(22.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(&icons::CLOSE, 12.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(move |x: &mut App, _tx: &mut rune::Tx| {
            if history {
                x.notices.remove(id);
            } else {
                x.notices.dismiss_balloon(id);
            }
            app::notify_persist(x);
            app::arm_notice_wake(x);
        });
    if history {
        // Flat row (Notifications.module.css:37-45): the close control rides at the row's
        // END of the flow instead of `.toastClose`'s absolute 8/8 — the row width is the
        // window's, unknown at build time (deviation D-7: same button/role/label).
        body_el.grow(1.0).min_w(0.0).w_full().child(close)
    } else {
        // Balloon: `.toastClose { position:absolute; top:8px; right:8px }` on the fixed 340px
        // card; plus the hover pause (Notifications.tsx:97-98): the pointer resting on the
        // balloon freezes its countdown (`App::hovered`, applied by notify_poll/arm_notice_wake).
        body_el.child(close.absolute(W - notify::TOAST_CLOSE_RIGHT - 22.0, notify::TOAST_CLOSE_TOP)).on_hover_change(
            move |a: &mut App, on: bool, tx: &mut rune::Tx| {
                a.clock_now = tx.clock();
                if on {
                    if !a.hovered.contains(&id) {
                        a.hovered.push(id);
                    }
                } else {
                    a.hovered.retain(|h| *h != id);
                }
                app::arm_notice_wake(a);
            },
        )
    }
}

/// The Notifications tool window body (`NotificationsToolWindow`, Notifications.tsx:128-164):
/// full-height column, entries newest first, filtered to `logged`, flat rows, and the
/// IDEA empty text ("No notifications"; EmptyState accepts an icon but never renders it —
/// Feedback.tsx:109-118, so none is drawn).
pub fn notifications_body(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let mut list = col()
        .key("notif-list")
        .role("list")
        .label("Notifications")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(rune::ScrollSpec::default());
    let items = s.notices.logged();
    if items.is_empty() {
        return list.items_center().justify_center().child(
            text("No notifications").key("notif-empty").font(k.ty.ui).color(t.fg_subtle).label("No notifications"),
        );
    }
    for item in items {
        list = list.child(toast_el(s, k, item, "notif-entry", true));
    }
    list
}

/// The window's header action (`NotificationsHeaderActions`, Notifications.tsx:166-178):
/// one IconButton icon="trash", title/aria-label "Clear All", size small iconSize 16,
/// `disabled={!loggedCount}`, onClick `clearNotifications()`.
pub fn notifications_header(s: &App, _k: &Kit) -> El {
    let t = theme::tokens();
    let count = s.notices.logged_count();
    let mut el = row()
        .key("notif-clear-all")
        .role("button")
        .label("Clear All")
        .help("Clear All")
        .w(24.0)
        .h(24.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(&icons::TRASH, 16.0).color(if count == 0 { t.fg_faint } else { t.fg_muted }));
    if count == 0 {
        el = el.aria_disabled(true);
    } else {
        el = el.hover(t.bg_toolbar_hover).on_press(|x: &mut App, _tx: &mut rune::Tx| {
            x.notices.clear();
            app::notify_persist(x);
        });
    }
    el
}

/// The footer's "Status Bar Widgets" menu (StatusBar.tsx:50-54 → `statusBarMenu`,
/// statusBarWidgets.ts:18-36): every TITLED widget in BAR order (left list then right list),
/// each a checkmark row whose run toggles visibility and persists the WHOLE map under the
/// global key `appearance.statusBarWidgets` (:39-44).
pub fn status_widgets_menu(s: &App, k: &Kit, layer: &mut Vec<El>, x: f32, y: f32) {
    let (left, right) = crate::statusw::order(&crate::statusw::registry());
    let entries = crate::statusw::widgets_menu(&left, &right, &s.widget_overrides)
        .into_iter()
        .map(|m| {
            let id = m.id.clone();
            let visible = m.checked;
            MenuEntry::item(MenuItem::new(m.label).key(format!("statusbar-widget-{id}")).checked(m.checked).on_select(
                move |a: &mut App| {
                    let next = crate::statusw::with_override(a.widget_overrides.clone(), &id, !visible);
                    a.widget_overrides = next.clone();
                    let value = serde_json::to_value(&next).unwrap_or_default();
                    app::set_setting(a, "appearance.statusBarWidgets", value);
                },
            ))
        })
        .collect();
    crate::menu::arm_menu(
        s,
        "statusbar-widgets-menu",
        Menu::new("statusbar-widgets-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Status Bar Widgets")
            .at(x, y)
            .open_state(&s.widgets_menu, |a: &mut App| &mut a.widgets_menu)
            .min_width(240.0),
        entries,
    )
    .build_overlay(k, layer);
}

/// The read-only confirm dialog (`confirm({title, message, ok})`, fileAttributes.ts:39-42;
/// texts from `readOnlyQuestion`, :13-17). G19 row 114: the reference's Messages API renders
/// a DIALOG in MessagesHost, not a balloon — so this is a card over the workbench. Windows
/// order (ui/Dialog.tsx `orderDialogButtons`): the default action first, Cancel after.
pub fn read_only_card(s: &App, k: &Kit) -> Option<El> {
    let p = s.read_only_prompt.as_ref()?;
    let t = theme::tokens();
    let title = p.title;
    let message = p.message.clone();
    let ok = p.confirm;
    Some(
        col()
            .key("read-only-dialog")
            .role("alertdialog")
            .label(title.to_string())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("read-only-card")
                    .w(420.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: centered titled confirm card → --radius-dialog 10
                    // (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
                    .child(
                        text(title.to_string())
                            .key("read-only-title")
                            .font(k.ty.ui_medium)
                            .color(t.fg_strong)
                            .label(title.to_string()),
                    )
                    .child(
                        text(message.clone())
                            .key("read-only-message")
                            .font(k.ty.ui)
                            .color(t.fg_secondary)
                            .label(message.clone()),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                theme::dialog_button(ok)
                                    .variant(ButtonVariant::Submit)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| app::answer_read_only(a, true))
                                    .build(k)
                                    .key("read-only-ok"),
                            )
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| app::answer_read_only(a, false))
                                    .build(k)
                                    .key("read-only-cancel"),
                            ),
                    ),
            ),
    )
}
